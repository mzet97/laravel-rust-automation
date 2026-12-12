use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::User;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let session = request.session().ok();
        let status = session.and_then(|session| session.get::<String>("status"));
        let user: Option<User> = request.user().await?;

        let auth = user.as_ref().map(|user| {
            json!({
                "id": user.id,
                "name": user.name,
                "email": user.email,
            })
        });

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => status,
            auth => auth,
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
