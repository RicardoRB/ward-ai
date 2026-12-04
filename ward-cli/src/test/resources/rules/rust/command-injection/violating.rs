use std::process::Command;

fn main() {
    let program = std::env::args().nth(1).unwrap();
    Command::new(program).status().unwrap();
    let arg = std::env::var("EXTRA").unwrap();
    let mut shell = Command::new("sh");
    shell.arg("-c").arg(arg);
    shell.status().unwrap();
}

fn forward(value: String) {
    spawn(value);
}

fn spawn(text: String) {
    Command::new("echo").args([text]).status().unwrap();
}

fn entry() {
    forward(std::env::args().nth(2).unwrap());
}

async fn list(Query(job): Query<Job>) {
    Command::new("ls").arg(job.dir).status().unwrap();
}

async fn convert(file: web::Path<String>) {
    Command::new("convert").arg(file.as_str()).status().unwrap();
}

async fn from_json(info: web::Json<Job>) {
    Command::new(&info.dir).status().unwrap();
}

async fn from_form(Form(job): Form<Job>) {
    Command::new("tar").args([job.dir]).status().unwrap();
}

async fn body(State(state): State<AppState>, text: String) {
    Command::new("sh").arg(text).status().unwrap();
}

async fn raw(req: HttpRequest) {
    let query = req.query_string();
    Command::new("echo").arg(query).status().unwrap();
}

#[get("/run/<tool>")]
fn run_tool(tool: &str) {
    Command::new(tool).status().unwrap();
}

#[post("/exec", data = "<job>")]
fn exec(job: Json<Job>) {
    Command::new(&job.dir).status().unwrap();
}
