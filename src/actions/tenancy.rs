//! Multi-tenant organization lifecycle actions with transactional invariants.

use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::models::{Organization, OrganizationInvitation, OrganizationMember, User};
use crate::support::authorization::Role;

pub async fn ensure_initial_organization(user: &User) -> laravel::Result<Organization> {
    if let Some(membership) =
        OrganizationMember::first_where(OrganizationMember::user_id.eq(user.id)).await?
        && let Some(org) = Organization::find(membership.organization_id).await?
    {
        return Ok(org);
    }

    let name = format!("{}'s Workspace", user.name);
    let base_slug = format!("workspace-{}", user.id);
    create_organization(user, &name, Some(&base_slug)).await
}

pub async fn create_organization(
    user: &User,
    name: &str,
    preferred_slug: Option<&str>,
) -> laravel::Result<Organization> {
    let trimmed = name.trim();
    let slug = match preferred_slug {
        Some(s) if !s.trim().is_empty() => s.trim().slug(),
        _ => format!("{}-{}", trimmed.slug(), laravel::str::uuid7()),
    };
    let owner_role = Role::Owner.as_str().to_string();
    let user_id = user.id;
    let org_name = trimmed.to_string();

    let org = db::transaction(async move |_tx| {
        let org = create!(Organization {
            name: org_name,
            slug: slug,
            created_by_user_id: user_id,
        })
        .await?;

        create!(OrganizationMember {
            organization_id: org.id,
            user_id: user_id,
            role: owner_role,
        })
        .await?;

        Ok(org)
    })
    .await?;

    crate::actions::audit::record(
        Some(user.id),
        Some(org.id),
        "organization.created",
        "organization",
        Some(org.id),
        Some(json!({ "name": org.name, "slug": org.slug })),
    )
    .await?;

    Ok(org)
}

pub async fn create_invitation(
    organization_id: i64,
    invited_by_user_id: i64,
    email: &str,
    role: Role,
) -> laravel::Result<(OrganizationInvitation, String)> {
    let raw_token = laravel::str::random(48);
    let token_hash = hex::encode(Sha256::digest(raw_token.as_bytes()));
    let expires_at = (laravel::now() + 7.days()).timestamp();
    let normalized_email = email.trim().to_ascii_lowercase();

    let invitation = create!(OrganizationInvitation {
        organization_id: organization_id,
        email: normalized_email.clone(),
        role: role.as_str().to_string(),
        token_hash: token_hash,
        invited_by_user_id: invited_by_user_id,
        expires_at: expires_at,
    })
    .await?;

    crate::actions::audit::record(
        Some(invited_by_user_id),
        Some(organization_id),
        "organization.member_invited",
        "organization_invitation",
        Some(invitation.id),
        Some(json!({ "email": normalized_email, "role": role.as_str() })),
    )
    .await?;

    Ok((invitation, raw_token))
}

pub async fn accept_invitation(
    user: &User,
    raw_token: &str,
) -> laravel::Result<Option<(Organization, Role)>> {
    let token_hash = hex::encode(Sha256::digest(raw_token.trim().as_bytes()));
    let user_id = user.id;
    let user_email = user.email.to_ascii_lowercase();
    let now = laravel::now().timestamp();

    let accepted = db::transaction(async move |tx| {
        let Some(invitation) = OrganizationInvitation::first_where(
            OrganizationInvitation::token_hash.eq(token_hash.clone()),
        )
        .await?
        else {
            return Ok(None);
        };

        if invitation.accepted_at.is_some()
            || invitation.expires_at <= now
            || invitation.email.to_ascii_lowercase() != user_email
        {
            return Ok(None);
        }

        let Some(role) = Role::parse(&invitation.role) else {
            return Ok(None);
        };

        let inv_id = invitation.id;
        let marked = db::query!(
            tx,
            "UPDATE organization_invitations SET accepted_at = {now}, updated_at = {now}
             WHERE id = {inv_id} AND accepted_at IS NULL"
        )
        .update()
        .await?;
        if marked != 1 {
            return Ok(None);
        }

        let org_id = invitation.organization_id;
        let existing = OrganizationMember::first_where(
            OrganizationMember::organization_id.eq(org_id)
                & OrganizationMember::user_id.eq(user_id),
        )
        .await?;

        let final_role = if let Some(member) = existing {
            Role::parse(&member.role).unwrap_or(role)
        } else {
            create!(OrganizationMember {
                organization_id: org_id,
                user_id: user_id,
                role: role.as_str().to_string(),
            })
            .await?;
            role
        };

        let Some(org) = Organization::find(org_id).await? else {
            return Ok(None);
        };

        Ok(Some((org, final_role)))
    })
    .await?;

    if let Some((ref org, role)) = accepted {
        crate::actions::audit::record(
            Some(user.id),
            Some(org.id),
            "organization.invitation_accepted",
            "organization",
            Some(org.id),
            Some(json!({ "role": role.as_str() })),
        )
        .await?;
    }

    Ok(accepted)
}

pub enum MemberMutationError {
    NotFound,
    LastOwner,
}

pub async fn update_member_role(
    organization_id: i64,
    actor_user_id: i64,
    member_id: i64,
    new_role: Role,
) -> laravel::Result<Result<(), MemberMutationError>> {
    let now = laravel::now().timestamp();
    let new_role_str = new_role.as_str().to_string();

    let outcome = db::transaction(async move |tx| {
        let rows = db::query!(
            tx,
            "SELECT id, role FROM organization_members WHERE organization_id = {organization_id} FOR UPDATE"
        )
        .select()
        .await?;

        let mut target_role: Option<String> = None;
        let mut owner_count = 0usize;
        for row in rows {
            let id: i64 = row.try_get("id")?;
            let role: String = row.try_get("role")?;
            if role == Role::Owner.as_str() {
                owner_count += 1;
            }
            if id == member_id {
                target_role = Some(role);
            }
        }

        let Some(current_role) = target_role else {
            return Ok(Err(MemberMutationError::NotFound));
        };

        if current_role == Role::Owner.as_str() && new_role != Role::Owner && owner_count <= 1 {
            return Ok(Err(MemberMutationError::LastOwner));
        }

        db::query!(
            tx,
            "UPDATE organization_members SET role = {new_role_str}, updated_at = {now}
             WHERE id = {member_id} AND organization_id = {organization_id}"
        )
        .update()
        .await?;

        Ok(Ok(()))
    })
    .await?;

    if outcome.is_ok() {
        crate::actions::audit::record(
            Some(actor_user_id),
            Some(organization_id),
            "organization.member_role_updated",
            "organization_member",
            Some(member_id),
            Some(json!({ "role": new_role.as_str() })),
        )
        .await?;
    }

    Ok(outcome)
}

pub async fn remove_member(
    organization_id: i64,
    actor_user_id: i64,
    member_id: i64,
) -> laravel::Result<Result<(), MemberMutationError>> {
    let outcome = db::transaction(async move |tx| {
        let rows = db::query!(
            tx,
            "SELECT id, role FROM organization_members WHERE organization_id = {organization_id} FOR UPDATE"
        )
        .select()
        .await?;

        let mut target_role: Option<String> = None;
        let mut owner_count = 0usize;
        for row in rows {
            let id: i64 = row.try_get("id")?;
            let role: String = row.try_get("role")?;
            if role == Role::Owner.as_str() {
                owner_count += 1;
            }
            if id == member_id {
                target_role = Some(role);
            }
        }

        let Some(current_role) = target_role else {
            return Ok(Err(MemberMutationError::NotFound));
        };

        if current_role == Role::Owner.as_str() && owner_count <= 1 {
            return Ok(Err(MemberMutationError::LastOwner));
        }

        db::query!(
            tx,
            "DELETE FROM organization_members WHERE id = {member_id} AND organization_id = {organization_id}"
        )
        .delete()
        .await?;

        Ok(Ok(()))
    })
    .await?;

    if outcome.is_ok() {
        crate::actions::audit::record(
            Some(actor_user_id),
            Some(organization_id),
            "organization.member_removed",
            "organization_member",
            Some(member_id),
            None,
        )
        .await?;
    }

    Ok(outcome)
}
