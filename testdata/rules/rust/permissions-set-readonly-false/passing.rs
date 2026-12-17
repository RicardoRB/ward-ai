fn readonly(path: &str) {
    let mut permissions = std::fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(true);
}

fn text() -> &'static str {
    "p.set_readonly(false)"
}
// p.set_readonly(false)
