fn reset(items: &mut Vec<u32>, text: &mut String) {
    items.clear();
    text.truncate(3);
    items.truncate(items.len() / 2);
    let note = "items.truncate(0)";
    // items.truncate(0)
    let _ = note;
}
