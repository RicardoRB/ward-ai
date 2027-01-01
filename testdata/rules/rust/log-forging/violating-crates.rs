use actix_web::web;
use axum::extract;
use crate::extract::Json;

async fn own_module(login: Json<Login>) {
    log::info!("login by {}", login.user);
}

async fn module_of_a_framework(login: web::Query<Login>) {
    log::info!("login by {}", login.user);
}

async fn brought_module(login: extract::Path<String>) {
    log::info!("login by {}", login.0);
}

async fn in_full(login: axum_extra::extract::Form<Login>) {
    log::info!("login by {}", login.user);
}

async fn with_a_constant_limit(login: web::Json<Login, LIMIT>) {
    log::info!("login by {}", login.user);
}

// a glob, or no `use` at all, says nothing of where the name is from
mod globbed {
    use some_ecs::prelude::*;

    async fn login(login: Query<Login>) {
        log::info!("login by {}", login.user);
    }
}

mod prelude_of_a_framework {
    use poem::prelude::*;
    use web::Query;

    async fn login(login: Query<Login>) {
        log::info!("login by {}", login.user);
    }
}

mod of_the_project {
    use super::*;
    use crate::requests::*;

    async fn login(login: requests::Query<Login>) {
        log::info!("login by {}", login.user);
    }
}
