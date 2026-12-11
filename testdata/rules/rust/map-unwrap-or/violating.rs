fn length(name: Option<String>, id: Result<u32, String>) -> usize {
    let a = name.map(|n| n.len()).unwrap_or(0);
    let b = id.map(|n| n as usize).unwrap_or_else(|_| 1);
    a + b
}
