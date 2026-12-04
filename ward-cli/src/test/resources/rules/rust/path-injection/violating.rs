use std::fs;
use std::fs::File;
use std::path::Path;

fn show() {
    let name = std::env::args().nth(1).unwrap();
    let text = fs::read_to_string(Path::new("/srv/files").join(&name)).unwrap();
    println!("{text}");
}

fn open() {
    let file = std::env::var("FILE").unwrap();
    File::open(format!("/srv/data/{}", file)).unwrap();
}

async fn download(Path(name): Path<String>) {
    fs::read(format!("/srv/files/{name}")).unwrap();
}

async fn upload(Json(file): Json<Upload>) {
    tokio::fs::write(file.path, b"data").await.unwrap();
}

async fn serve(query: web::Query<Upload>) {
    actix_files::NamedFile::open(&query.path).unwrap();
}

async fn options(Query(file): Query<Upload>) {
    std::fs::OpenOptions::new().write(true).open(file.path).unwrap();
}

#[get("/file/<name>")]
fn file(name: PathBuf) {
    File::open(Path::new("/srv").join(name)).unwrap();
}
