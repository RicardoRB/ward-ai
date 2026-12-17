fn run(ready: bool) -> bool {
    if ready {
        start();
    }
    let both = ready && start();
    ready || stop()
}

fn start() -> bool {
    true
}

fn stop() -> bool {
    false
}

fn text() -> &'static str {
    "ready && start();"
}
// ready && start();
