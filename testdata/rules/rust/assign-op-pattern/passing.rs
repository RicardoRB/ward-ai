struct Counter {
    total: u32,
}

fn bump(mut x: u32, y: u32, counter: &mut Counter) -> u32 {
    x += 1;
    x = y + 1;
    x = y - x;
    counter.total = x + counter.total;
    x = x + y + 1;
    let text = "x = x + 1";
    // x = x + 1
    x + text.len() as u32
}

struct Event {
    ready: Ready,
}

fn without_sub_assign(event: &mut Event, seen: Ready, mut mask: Mask, other: Mask) {
    event.ready = event.ready - seen;
    mask = mask | other;
}
