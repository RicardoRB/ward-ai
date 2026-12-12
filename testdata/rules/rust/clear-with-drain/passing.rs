fn keep(mut items: Vec<u32>) -> Vec<u32> {
    items.clear();
    items.drain(1..);
    let taken: Vec<u32> = items.drain(..2).collect();
    let text = "items.drain(..);";
    // items.drain(..);
    let _ = text;
    taken
}
