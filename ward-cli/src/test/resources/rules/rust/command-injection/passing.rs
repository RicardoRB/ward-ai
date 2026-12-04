use std::process::Command;

fn main() {
    let count = std::env::args().nth(1).unwrap().parse::<u32>().unwrap();
    Command::new("head").arg("-n").arg(count.to_string()).status().unwrap();
    Command::new("ls").arg("-l").status().unwrap();
}

fn fixed() {
    let name = String::from("report");
    Command::new("cat").arg(name).status().unwrap();
}

async fn count(Path(lines): Path<u32>) {
    Command::new("head").arg("-n").arg(lines.to_string()).status().unwrap();
}

async fn parsed(Query(job): Query<Job>) {
    let lines = job.dir.parse::<u32>().unwrap();
    Command::new("head").arg(lines.to_string()).status().unwrap();
}

async fn health(State(state): State<AppState>, data: web::Data<AppState>) {
    Command::new("uptime").status().unwrap();
}

#[get("/size/<bytes>")]
fn size(bytes: u64, jar: &CookieJar<'_>) {
    Command::new("truncate").arg(bytes.to_string()).status().unwrap();
}

fn helper(text: String) {
    Command::new("echo").arg(text).status().unwrap();
}

async fn plain_body(text: String) {
    Command::new("echo").arg(text).status().unwrap();
}

fn show(path: &std::path::Path) {
    Command::new("cat").arg(path).status().unwrap();
}
