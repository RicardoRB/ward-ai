fn spin(ready: bool) {
    while ready {
        work();
    }
}

fn watched(ready: bool) {
    while ready {
        log!("waiting {}", ready);
    }
}

fn shadowed(running: bool) {
    while running {
        let running = poll();
        see(running);
    }
}
