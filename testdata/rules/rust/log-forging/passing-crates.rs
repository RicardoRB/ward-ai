use some_ecs::system::Query;
use some_ecs::{system, world::Query as Lookup};

// an extractor takes one type argument: with more, the type is none, wherever the name is from
fn windows(changed: Query<(Entity, &mut Window), Changed<Window>>) {
    log::info!("changed {:?}", changed);
}

fn filtered(changed: axum::extract::Query<Entity, Window>) {
    log::info!("changed {:?}", changed);
}

// one argument, and a `use` says that the name is from a crate that is no web framework
fn one(windows: Query<&Window>) {
    log::info!("windows {:?}", windows);
}

fn renamed(windows: Lookup<&Window>) {
    log::info!("windows {:?}", windows);
}

fn through_a_module(windows: system::Query<&Window>) {
    log::info!("windows {:?}", windows);
}

fn in_full(windows: other_ecs::system::Query<&Window>) {
    log::info!("windows {:?}", windows);
}

fn from_the_root(path: ::other_ecs::Path<Window>) {
    log::info!("path {:?}", path);
}
