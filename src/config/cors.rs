use laravel::config::cors::{Allowed, Cors};
use laravel::config::{self, Env};
use laravel::time::ToSpan;

#[config::section]
fn cors(env: &Env) -> Cors {
    let explicit: Vec<String> = env
        .get::<String>("CORS_ALLOWED_ORIGINS")
        .unwrap_or_default()
        .split(',')
        .map(|entry| entry.trim().to_string())
        .filter(|entry| !entry.is_empty())
        .collect();

    let origins = if explicit.iter().any(|entry| entry == "*") {
        Allowed::Any
    } else if !explicit.is_empty() {
        Allowed::only(explicit)
    } else {
        let app_env = env
            .get::<String>("APP_ENV")
            .unwrap_or_else(|| "production".to_string());
        let app_url = env
            .get::<String>("APP_URL")
            .map(|url| url.trim_end_matches('/').to_string())
            .filter(|url| !url.is_empty());

        if app_env == "production"
            && let Some(origin) = app_url
        {
            Allowed::only([origin])
        } else {
            Allowed::Any
        }
    };

    Cors {
        paths: vec!["api/*".to_owned()],
        methods: Allowed::Any,
        origins,
        origin_patterns: Vec::new(),
        headers: Allowed::Any,
        exposed_headers: Vec::new(),
        max_age: Some(600.seconds().into()),
        credentials: false,
    }
}
