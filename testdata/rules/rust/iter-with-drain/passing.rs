use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

fn partial(mut items: Vec<String>) {
    for item in items.drain(1..) {
        println!("{item}");
    }
    for item in items {
        println!("{item}");
    }
}

fn front(mut waiting: VecDeque<u32>) {
    for job in waiting.drain(..2) {
        println!("{job}");
    }
}

fn text(mut line: String) {
    for letter in line.drain(..) {
        println!("{letter}");
    }
}

fn table(mut ages: HashMap<String, u32>) {
    for (name, age) in ages.drain() {
        println!("{name} {age}");
    }
}

struct Inbox {
    items: Vec<u32>,
}

impl Inbox {
    fn flush(&mut self) {
        for item in self.items.drain(..) {
            println!("{item}");
        }
    }
}

fn field(mut inbox: Inbox) {
    for item in inbox.items.drain(..) {
        println!("{item}");
    }
}

fn tuple_field(mut pair: (Vec<u32>, u32)) {
    for item in pair.0.drain(..) {
        println!("{item}");
    }
}

fn borrowed(items: &mut Vec<u32>) {
    for item in items.drain(..) {
        println!("{item}");
    }
}

fn reborrowed(mut other: Vec<u32>) {
    let view = &mut other;
    for item in view.drain(..) {
        println!("{item}");
    }
}

fn refilled(mut items: Vec<u32>) {
    for item in items.drain(..) {
        println!("{item}");
    }
    items.push(1);
}

fn measured(mut items: Vec<u32>) -> usize {
    for item in items.drain(..) {
        println!("{item}");
    }
    items.capacity()
}

fn returned(mut items: Vec<u32>) -> Vec<u32> {
    for item in items.drain(..) {
        println!("{item}");
    }
    items
}

fn captured(mut items: Vec<u32>) {
    for item in items.drain(..) {
        println!("{item}");
    }
    println!("{items:?}");
}

fn in_a_macro(mut items: Vec<u32>) {
    for item in items.drain(..) {
        println!("{item}");
    }
    assert!(items.is_empty());
}

fn pointed(mut items: Vec<u32>) {
    let start = items.as_ptr();
    for item in items.drain(..) {
        println!("{item}");
    }
    println!("{start:?}");
}

fn outer_vector(mut items: Vec<u32>) {
    for round in 0..3 {
        for item in items.drain(..) {
            println!("{round} {item}");
        }
    }
}

fn outer_while(mut items: Vec<u32>, mut rounds: u32) {
    while rounds > 0 {
        for item in items.drain(..) {
            println!("{item}");
        }
        rounds -= 1;
    }
}

fn in_a_closure(mut items: Vec<u32>) {
    let mut run = || {
        for item in items.drain(..) {
            println!("{item}");
        }
    };
    run();
}

async fn in_an_async_block(mut items: Vec<u32>) {
    let task = async {
        for item in items.drain(..) {
            println!("{item}");
        }
    };
    task.await;
}

struct Basket(Vec<u32>);

impl Basket {
    fn drain(&mut self, _range: std::ops::RangeFull) -> std::vec::IntoIter<u32> {
        std::mem::take(&mut self.0).into_iter()
    }
}

fn own_drain(mut basket: Basket) {
    for item in basket.drain(..) {
        println!("{item}");
    }
}

fn guarded(shared: &Mutex<Vec<u32>>) {
    let mut held = shared.lock().unwrap();
    for item in held.drain(..) {
        println!("{item}");
    }
}

fn unknown(mut mystery: Mystery) {
    for item in mystery.drain(..) {
        println!("{item}");
    }
}

// for item in items.drain(..) in a comment
const NOTE: &str = "for item in items.drain(..)";
