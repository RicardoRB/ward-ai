use std::path::{Path, PathBuf};

fn build(base: &Path, names: &[&str]) -> PathBuf {
    let joined = names.join("/");
    let relative = base.join("data");
    let text = "/data";
    // base.join("/data")
    relative.join(joined).join(text.trim_start_matches('/'))
}
