//! Exhaustive typed RBAC (`Role` and `Permission`).
//! Unknown role or permission strings always fail closed (`None`).

use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Administrator,
    Developer,
    Operator,
    Viewer,
}

impl Role {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "owner" => Some(Self::Owner),
            "administrator" | "admin" => Some(Self::Administrator),
            "developer" => Some(Self::Developer),
            "operator" => Some(Self::Operator),
            "viewer" => Some(Self::Viewer),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Administrator => "administrator",
            Self::Developer => "developer",
            Self::Operator => "operator",
            Self::Viewer => "viewer",
        }
    }

    pub const fn grants(self, permission: Permission) -> bool {
        use Permission::*;

        match self {
            Self::Owner | Self::Administrator => true,
            Self::Developer => matches!(
                permission,
                WorkflowsRead
                    | WorkflowsCreate
                    | WorkflowsUpdate
                    | WorkflowsPublish
                    | WorkflowsExecute
                    | WorkflowsDelete
                    | ExecutionsRead
                    | ExecutionsCancel
                    | CredentialsCreate
                    | CredentialsUse
                    | CredentialsRotate
                    | IntegrationsManage
            ),
            Self::Operator => matches!(
                permission,
                WorkflowsRead
                    | WorkflowsExecute
                    | ExecutionsRead
                    | ExecutionsCancel
                    | CredentialsUse
            ),
            Self::Viewer => matches!(permission, WorkflowsRead | ExecutionsRead),
        }
    }

    pub fn granted_permissions(self) -> Vec<&'static str> {
        Permission::ALL
            .iter()
            .copied()
            .filter(|perm| self.grants(*perm))
            .map(Permission::as_str)
            .collect()
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Permission {
    WorkflowsRead,
    WorkflowsCreate,
    WorkflowsUpdate,
    WorkflowsPublish,
    WorkflowsExecute,
    WorkflowsDelete,
    ExecutionsRead,
    ExecutionsCancel,
    CredentialsCreate,
    CredentialsUse,
    CredentialsRotate,
    CredentialsDelete,
    IntegrationsManage,
    MembersManage,
    AuditRead,
}

impl Permission {
    pub const ALL: [Self; 15] = [
        Self::WorkflowsRead,
        Self::WorkflowsCreate,
        Self::WorkflowsUpdate,
        Self::WorkflowsPublish,
        Self::WorkflowsExecute,
        Self::WorkflowsDelete,
        Self::ExecutionsRead,
        Self::ExecutionsCancel,
        Self::CredentialsCreate,
        Self::CredentialsUse,
        Self::CredentialsRotate,
        Self::CredentialsDelete,
        Self::IntegrationsManage,
        Self::MembersManage,
        Self::AuditRead,
    ];

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "workflows.read" => Some(Self::WorkflowsRead),
            "workflows.create" => Some(Self::WorkflowsCreate),
            "workflows.update" => Some(Self::WorkflowsUpdate),
            "workflows.publish" => Some(Self::WorkflowsPublish),
            "workflows.execute" => Some(Self::WorkflowsExecute),
            "workflows.delete" => Some(Self::WorkflowsDelete),
            "executions.read" => Some(Self::ExecutionsRead),
            "executions.cancel" => Some(Self::ExecutionsCancel),
            "credentials.create" => Some(Self::CredentialsCreate),
            "credentials.use" => Some(Self::CredentialsUse),
            "credentials.rotate" => Some(Self::CredentialsRotate),
            "credentials.delete" => Some(Self::CredentialsDelete),
            "integrations.manage" => Some(Self::IntegrationsManage),
            "members.manage" => Some(Self::MembersManage),
            "audit.read" => Some(Self::AuditRead),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WorkflowsRead => "workflows.read",
            Self::WorkflowsCreate => "workflows.create",
            Self::WorkflowsUpdate => "workflows.update",
            Self::WorkflowsPublish => "workflows.publish",
            Self::WorkflowsExecute => "workflows.execute",
            Self::WorkflowsDelete => "workflows.delete",
            Self::ExecutionsRead => "executions.read",
            Self::ExecutionsCancel => "executions.cancel",
            Self::CredentialsCreate => "credentials.create",
            Self::CredentialsUse => "credentials.use",
            Self::CredentialsRotate => "credentials.rotate",
            Self::CredentialsDelete => "credentials.delete",
            Self::IntegrationsManage => "integrations.manage",
            Self::MembersManage => "members.manage",
            Self::AuditRead => "audit.read",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_roles_and_permissions_fail_closed() {
        assert_eq!(Role::parse("superadmin"), None);
        assert_eq!(Role::parse(""), None);
        assert_eq!(Permission::parse("root.all"), None);
        assert_eq!(Permission::parse(""), None);
    }

    #[test]
    fn least_privilege_matrix_holds() {
        assert!(Role::Owner.grants(Permission::AuditRead));
        assert!(Role::Owner.grants(Permission::MembersManage));
        assert!(Role::Owner.grants(Permission::CredentialsDelete));

        assert!(Role::Developer.grants(Permission::WorkflowsPublish));
        assert!(Role::Developer.grants(Permission::CredentialsCreate));
        assert!(Role::Developer.grants(Permission::CredentialsRotate));
        assert!(!Role::Developer.grants(Permission::CredentialsDelete));
        assert!(!Role::Developer.grants(Permission::MembersManage));
        assert!(!Role::Developer.grants(Permission::AuditRead));

        assert!(Role::Operator.grants(Permission::WorkflowsExecute));
        assert!(Role::Operator.grants(Permission::CredentialsUse));
        assert!(!Role::Operator.grants(Permission::WorkflowsCreate));
        assert!(!Role::Operator.grants(Permission::CredentialsCreate));

        assert!(Role::Viewer.grants(Permission::WorkflowsRead));
        assert!(Role::Viewer.grants(Permission::ExecutionsRead));
        assert!(!Role::Viewer.grants(Permission::WorkflowsExecute));
        assert!(!Role::Viewer.grants(Permission::CredentialsUse));
    }
}
