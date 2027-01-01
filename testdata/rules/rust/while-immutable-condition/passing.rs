fn changes() {
    let mut running = true;
    while running {
        running = step();
    }
}

fn leaves(ready: bool) {
    while ready {
        if done() {
            break;
        }
    }
}

fn returns(ready: bool) -> u8 {
    while ready {
        return 1;
    }
    0
}

fn borrowed(mut flag: bool) {
    while flag {
        stop(&mut flag);
    }
}

fn compare(count: u8) {
    while count < 3 {
        work();
    }
}

// while ready { work(); } in a comment
const NOTE: &str = "while ready { work(); }";

async fn drain(mut rx: Receiver) {
    let mut open = true;
    while open {
        tokio::select! {
            Some(x) = rx.recv() => record(x),
            else => { open = false; }
        }
    }
}
