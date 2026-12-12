use laravel::model::update;
use laravel::prelude::*;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateLocaleInput {
    #[validate(required, max_length(16))]
    pub locale: String,
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<UpdateLocaleInput>,
) -> laravel::Result<Redirect> {
    let normalized = match form.locale.trim() {
        "pt-BR" => "pt-BR",
        "en-US" => "en-US",
        _ => laravel::validation::invalid!(locale => "Supported locales are en-US and pt-BR."),
    };

    update!(user {
        locale: normalized.to_string(),
    })
    .await?;
    session.put("locale", normalized);

    Ok(Redirect::back().with("status", "Locale updated."))
}
