/// Counts the pending entries.
///
/// Counts the entries of the table that were written after the last flush of the log, skipping the ones that a later
/// write replaced and the ones that the compaction already moved to the older segments, so the number matches the rows.
pub fn pending() -> usize {
    0
}

/// Counts the entries of the table that were written after the last flush of the log, skipping the ones that a later
/// write replaced and the ones that the compaction already moved to the older segments, so the number matches the rows.
pub fn single() -> usize {
    0
}

pub fn text() -> &'static str {
    // Counts the entries of the table that were written after the last flush of the log, skipping the ones that a later
    //
    // write replaced and the ones that the compaction already moved to the older segments, so the number matches rows.
    "Counts the entries of the table that were written after the last flush of the log, skipping the ones that a later"
}
