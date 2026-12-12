/// Things to read, see [guide].
///
/// - an item that mentions [guide]
/// - another item: with a colon
///
/// [guide]: https://example.invalid/guide
pub fn read() {
    let text = "/// - [guide]: https://example.invalid/guide";
    // /// - [guide]: https://example.invalid/guide
    let _ = text;
}
