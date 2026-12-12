use laravel::inertia::{self, Page, props};

pub async fn show() -> Page {
    inertia::render(
        "Welcome",
        props! {
            name => laravel::config().app.name.clone(),
            milestone => "M1 — Platform Foundation",
        },
    )
}
