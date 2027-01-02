//! The checks on tasks, closures and what a call returns.
use crate::domain::checks::over_facts::OverFacts;
use super::factories::finder;
use crate::domain::checks::asynchrony::AsyncWithoutAwait;
use crate::domain::checks::trailing_closures::TrailingClosure;
use crate::domain::checks::concurrency;
use crate::domain::checks::escaping;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("swift-unneeded-escaping".to_owned(), finder(escaping::unneeded_escaping)),
        ("swift-incompatible-concurrency-annotation".to_owned(), finder(concurrency::incompatible_concurrency_annotation)),
        ("swift-accessibility-trait-for-button".to_owned(), finder(crate::domain::checks::gestures::tap_without_trait)),
        ("swift-discarded-observer".to_owned(), finder(crate::domain::checks::returned::discarded_observer)),
        ("swift-unhandled-throwing-task".to_owned(), finder(crate::domain::checks::returned::unhandled_task)),
        ("swift-async-without-await".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Project(Box::new(OverFacts(AsyncWithoutAwait { message }))))
        })),
        ("swift-trailing-closure".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Project(Box::new(OverFacts(TrailingClosure { message }))))
        })),
    ]
}
