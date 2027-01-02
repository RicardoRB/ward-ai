//! The checks on calls whose receiver the file declares.
use crate::domain::checks::array_init::ArrayInit;
use crate::domain::checks::key_paths::BlockBasedKvo;
use crate::domain::checks::collection_literals::EmptyCollectionLiteral;
use crate::domain::checks::disjoint::IsDisjoint;
use crate::domain::checks::notification_center::NotificationCenterDetachment;
use crate::domain::checks::sequences::TypesafeArrayInit;
use crate::domain::checks::enumerated::UnusedEnumerated;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("swift-typesafe-array-init".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(TypesafeArrayInit { message })))
        })),
        ("swift-unused-enumerated".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(UnusedEnumerated { message })))
        })),
        ("swift-is-disjoint".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(IsDisjoint { message })))
        })),
        ("swift-block-based-kvo".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(BlockBasedKvo { message })))
        })),
        ("swift-array-init".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(ArrayInit { message })))
        })),
        ("swift-empty-collection-literal".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(EmptyCollectionLiteral { message })))
        })),
        ("swift-notification-center-detachment".to_owned(), CheckFactory::new(|body| {
            let message = body.required("message")?;
            Ok(BuiltCheck::Unit(Box::new(NotificationCenterDetachment { message })))
        })),
    ]
}
