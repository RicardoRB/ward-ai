fn take_some(mut items: Vec<u32>) -> Vec<u32> {
    let head: Vec<u32> = items.drain(..2).collect();
    let all = std::mem::take(&mut items);
    let text = "items.drain(..).collect()";
    // items.drain(..).collect()
    let _ = (text, all);
    head
}
