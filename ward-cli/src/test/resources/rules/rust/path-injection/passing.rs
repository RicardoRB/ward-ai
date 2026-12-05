use std::fs;
use std::path::Path;

fn show() {
    let name = std::env::args().nth(1).unwrap();
    let last = Path::new(&name).file_name().unwrap();
    let text = fs::read_to_string(Path::new("/srv/files").join(last)).unwrap();
    println!("{text}");
}

fn fixed() {
    fs::read_to_string("/etc/hostname").unwrap();
}

async fn download(Path(name): Path<String>) {
    let last = std::path::Path::new(&name).file_name().unwrap();
    fs::read(std::path::Path::new("/srv/files").join(last)).unwrap();
}

async fn by_id(Path(id): Path<u64>) {
    fs::read(format!("/srv/files/{id}")).unwrap();
}

async fn config(State(state): State<AppState>) {
    tokio::fs::read_to_string("/etc/app.toml").await.unwrap();
}

fn read_known(path: &Path) {
    fs::read(path).unwrap();
}
