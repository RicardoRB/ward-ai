//! The factories of the concurrency checks.
use super::factories::{Plain, built, plain_and_low};
use crate::domain::checks::concurrency::{
    cancel_checks, concurrent_maps, executor_and_locks, guarded_by, inconsistent_sync, lazy_init_and_wait,
    lock_exposure, lock_scope, monitor_fields, shared_maps, shared_variable, sync_accessor,
    synchronized_null_check, thread_run, thread_safe_fields, unlock_checks,
};
use crate::domain::checks::concurrency::partial_construction::partial_construction;
use crate::domain::checks::finder_checks::TypedHitCheck;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::regex::JavaRegex;

const PLAIN: [Plain; 13] = [
    ("partial-construction", partial_construction),
    ("synchronize-on-non-final-field", monitor_fields::synchronize_on_non_final_field),
    ("static-guarded-by-instance", monitor_fields::static_guarded_by_instance),
    ("sync-set-unsync-get", sync_accessor::sync_set_unsync_get),
    ("concurrent-sequence", concurrent_maps::concurrent_sequence),
    ("thread-resource", shared_variable::thread_resource),
    ("overriding-thread-run", thread_run::overriding_thread_run),
    ("volatile-increment", thread_run::volatile_increment),
    ("unshared-boxed-lock", executor_and_locks::unshared_boxed_lock),
    ("synchronized-null-check", synchronized_null_check::synchronized_null_check),
    ("unsafe-lock-object", lock_exposure::unsafe_lock_object),
    ("unsafe-view-lock", lock_exposure::unsafe_view_lock),
    ("thread-safe-fields", thread_safe_fields::thread_safe_fields),
];

/// Checks that decide from a name as written, so they report with low certainty.
const NAMED: [Plain; 2] = [
    ("interrupting-cancel", cancel_checks::interrupting_cancel),
    ("use-concurrent-hash-map", shared_maps::use_concurrent_hash_map),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_and_low(&PLAIN, &NAMED);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("inconsistent-sync".to_owned(), CheckFactory::new(inconsistent_sync)),
        ("unlock-without-lock".to_owned(), CheckFactory::new(unlock_without_lock)),
        (
            "lazy-static-init".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let name = body.required("mode")?;
                let mode = lazy_init_and_wait::LazyMode::named(&name).ok_or_else(|| {
                    BodyError::Invalid(format!("unknown lazy-static-init mode '{name}'"))
                })?;
                built(body, lazy_init_and_wait::lazy_static_init(mode))
            }),
        ),
        (
            "wait-context".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let name = body.required("mode")?;
                let mode = lazy_init_and_wait::WaitMode::named(&name)
                    .ok_or_else(|| BodyError::Invalid(format!("unknown wait-context mode '{name}'")))?;
                built(body, lazy_init_and_wait::wait_context(mode))
            }),
        ),
        (
            "unsynchronized-static-formatter".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(body, lazy_init_and_wait::unsynchronized_static_formatter())
            }),
        ),
        (
            "shared-variable".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let mode = body.required("mode")?;
                let mode = shared_variable::Mode::named(&mode).ok_or_else(|| {
                    BodyError::Invalid(format!("unknown shared-variable mode {mode}"))
                })?;
                built(body, shared_variable::shared_variable(mode))
            }),
        ),
        (
            "guarded-by".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    guarded_by::guarded_by(body.boolean_or("skip-private", false)?),
                )
            }),
        ),
        (
            "lock-scope-call".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let call = JavaRegex::new(&body.required("call")?)
                    .map_err(|error| BodyError::Invalid(error.to_string()))?;
                let presence = |key: &str| -> Result<lock_scope::Presence, BodyError> {
                    let name = body.string_or(key, "any")?;
                    lock_scope::Presence::named(&name)
                        .ok_or_else(|| BodyError::Invalid(format!("unknown {key} presence {name}")))
                };
                built(
                    body,
                    lock_scope::lock_scope_call(call, presence("lock")?, presence("loop")?),
                )
            }),
        ),
        (
            "scheduled-pool-without-core-threads".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                built(
                    body,
                    executor_and_locks::scheduled_pool_without_core_threads(body.integer("java-release")?),
                )
            }),
        ),
    ])
}

fn inconsistent_sync(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    built(body, inconsistent_sync::inconsistent_sync())
}

fn unlock_without_lock(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = unlock_checks::unlock_without_lock(body.strings("types")?.into_iter().collect());
    Ok(BuiltCheck::Unit(Box::new(TypedHitCheck::new(
        body.required("message")?,
        unlock_checks::need(),
        find,
    ))))
}
