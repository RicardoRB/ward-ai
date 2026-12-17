fn run(ready: bool) {
    ready && start();
    ready || stop();
}

fn start() -> bool {
    true
}

fn stop() -> bool {
    false
}
