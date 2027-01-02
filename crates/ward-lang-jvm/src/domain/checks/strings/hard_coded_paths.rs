//! Paths of a device written into the code.
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_engine::domain::check::leaf_text;

const SD_CARD_ROOTS: [&str; 4] = ["/sdcard", "/mnt/sdcard", "/mnt/external_sd", "/mnt/media_rw"];

/// A string literal that is a fixed path on the external storage of an Android device.
pub fn hard_coded_sd_card_path() -> FindBoxed {
    Box::new(|root, _| {
        all_descendants(root)
            .into_iter()
            .filter(|n| n.kind == "STRING_LITERAL")
            .filter(|n| {
                let value = leaf_text(n).trim_matches('"');
                SD_CARD_ROOTS.iter().any(|r| value == *r || value.strip_prefix(r).is_some_and(|rest| rest.starts_with('/')))
            })
            .map(|n| Hit::at(n.span))
            .collect()
    })
}
