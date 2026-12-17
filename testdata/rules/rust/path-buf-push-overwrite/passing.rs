use std::path::PathBuf;

fn build() -> PathBuf {
    let mut path = PathBuf::from("/srv");
    path.push("data");
    path.push("/");
    let text = "/data";
    // path.push("/data");
    path.push(text.trim_start_matches('/'));
    path
}
