use laravel::inertia::{self, Page, props};

pub async fn show() -> Page {
    inertia::render(
        "Welcome",
        props! {
            name => laravel::config().app.name.clone(),
            milestone => "M0 — Research & SDD Foundation",
        },
    )
}
