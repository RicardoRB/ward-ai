//! The checks on types the source states.
use super::factories::{message_only};
use crate::domain::lints;
use crate::domain::typed::{ForKvMapCheck, GetFirstCheck, IterKvMapCheck, LenZeroCheck, ManualContainsCheck, MapCloneCheck, RedundantClosureCheck};
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-get-first".to_owned(), message_only(GetFirstCheck::boxed)),
        ("rust-for-kv-map".to_owned(), message_only(ForKvMapCheck::boxed)),
        ("rust-iter-kv-map".to_owned(), message_only(|message| lints::needing(IterKvMapCheck::boxed(message), lints::into_keys))),
        ("rust-manual-contains".to_owned(), message_only(ManualContainsCheck::boxed)),
        ("rust-len-zero".to_owned(), message_only(LenZeroCheck::boxed)),
        ("rust-map-clone".to_owned(), message_only(MapCloneCheck::boxed)),
        ("rust-redundant-closure".to_owned(), message_only(RedundantClosureCheck::boxed)),
    ]
}
