struct Report {
    title: String,
}

fn consumed(report: Report) -> String {
    report.title
}

fn forwarded(names: Vec<String>) -> usize {
    count_all(names)
}

fn count_all(names: Vec<String>) -> usize {
    names.into_iter().count()
}

fn copied(value: u32) -> u32 {
    value + 1
}

fn optional(value: Option<String>) -> bool {
    value.is_some()
}

fn shared_pointer(value: std::rc::Rc<String>) -> usize {
    value.len()
}

fn mutated(mut names: Vec<String>) -> usize {
    names.push(String::new());
    names.len()
}

fn pushed(names: Vec<String>) -> usize {
    let mut all = Vec::new();
    all.extend(names);
    all.len()
}

fn stored(report: Report) -> Vec<Report> {
    vec![report]
}

fn printed(text: String) {
    println!("{text}");
}

pub fn exported(names: Vec<String>) -> usize {
    names.len()
}

fn generic<T: AsRef<str>>(value: T) -> usize {
    value.as_ref().len()
}

fn in_closure(text: String) -> impl Fn() -> usize {
    move || text.len()
}

fn unused(_names: Vec<String>) {}

fn spawn<F: std::future::Future + Send + 'static>(task: F) {
    drop(task);
}

fn boxed<F: Fn() -> usize + 'static>(task: F) -> Box<dyn Fn() -> usize> {
    Box::new(task)
}

async fn pause() {}

// Each future below outlives the caller's values, so it has to own what it was given.
async fn served(urls: Vec<&'static str>) {
    pause().await;
    for url in &urls {
        drop(url.len());
    }
}

fn starts() {
    spawn(served(Vec::new()));
}

async fn kept(names: Vec<String>) -> usize {
    names.len()
}

fn keeps() -> std::pin::Pin<Box<dyn std::future::Future<Output = usize> + Send>> {
    Box::pin(kept(Vec::new()))
}

struct Server;

impl Server {
    async fn run(&self, urls: Vec<String>) -> usize {
        urls.len()
    }
}

fn runs() {
    spawn(async move {
        let server = Server;
        server.run(Vec::new()).await;
    });
    let held = Server.run(Vec::new());
    drop(held);
}

fn in_a_task(names: Vec<String>) {
    spawn(async move {
        pause().await;
        drop(names.clone());
        drop(names.len());
    });
}

fn in_a_thread(names: Vec<String>) -> std::thread::JoinHandle<usize> {
    std::thread::spawn(move || names.len())
}

fn nested_closure(names: Vec<String>) -> Box<dyn Fn() -> usize> {
    boxed(move || {
        let count = || names.len();
        count()
    })
}

fn closure_in_a_move_closure(names: Vec<String>) -> Box<dyn Fn() -> usize> {
    let outer = move || {
        let inner = || names.len();
        inner()
    };
    Box::new(outer)
}

fn returned_future(names: Vec<String>) -> impl std::future::Future<Output = usize> {
    async move { names.len() }
}

fn spawns_returned() {
    spawn(returned_future(Vec::new()));
}

fn pinned_future(names: Vec<String>) -> std::pin::Pin<Box<dyn std::future::Future<Output = usize>>> {
    Box::pin(async move { names.len() })
}

fn opaque(names: Vec<String>) -> impl std::fmt::Display {
    names.len()
}

fn shows() -> Box<dyn std::fmt::Display> {
    Box::new(opaque(Vec::new()))
}

macro_rules! start_all {
    ($($task:expr),*) => {
        $(spawn($task);)*
    };
}

async fn joined(names: Vec<String>) {
    pause().await;
    drop(names.len());
}

fn starts_all() {
    start_all!(joined(Vec::new()));
}
