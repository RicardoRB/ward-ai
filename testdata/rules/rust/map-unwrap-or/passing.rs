fn length(name: Option<String>, id: Option<u32>) -> usize {
    let a = name.map_or(0, |n| n.len());
    let b = id.map(|n| n as usize);
    let c = id.unwrap_or(2);
    let d = name.as_ref().map(|n| n.len()).filter(|n| *n > 0);
    let text = "name.map(f).unwrap_or(0)";
    // name.map(f).unwrap_or(0)
    a + b.unwrap_or(1) + c as usize + d.unwrap_or(0) + text.len()
}
