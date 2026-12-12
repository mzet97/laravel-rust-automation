use laravel::prelude::*;

use crate::http::handlers::{health, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/health/live", health::live);
    route.get("/health/ready", health::ready);
}
