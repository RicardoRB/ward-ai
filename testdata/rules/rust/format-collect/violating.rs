fn join(items: &[u32]) -> String {
    items.iter().map(|item| format!("{item},")).collect::<String>()
}
