use std::path::PathBuf;

fn build() -> PathBuf {
    let mut path = PathBuf::from("/srv");
    path.push("/data");
    path
}
