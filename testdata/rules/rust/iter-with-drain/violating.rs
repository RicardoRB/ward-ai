use std::collections::{BinaryHeap, VecDeque};

fn parameter(mut items: Vec<String>) {
    for item in items.drain(..) {
        println!("{item}");
    }
}

fn local() {
    let mut names = vec![String::new()];
    names.push(String::new());
    for name in names.drain(..) {
        println!("{name}");
    }
}

fn queue(mut waiting: VecDeque<u32>) {
    for job in waiting.drain(..) {
        println!("{job}");
    }
}

fn heap() {
    let mut scores = BinaryHeap::from([3, 1, 2]);
    for score in scores.drain() {
        println!("{score}");
    }
}

fn each_round(rounds: u32) {
    for round in 0..rounds {
        let mut batch = vec![round];
        for value in batch.drain(..) {
            println!("{value}");
        }
    }
}

fn in_a_closure() {
    let run = || {
        let mut batch = vec![1];
        for value in batch.drain(..) {
            println!("{value}");
        }
    };
    run();
}

fn labelled((mut left, right): (Vec<u8>, u8)) -> u8 {
    'items: for item in left.drain(..) {
        if item == right {
            break 'items;
        }
    }
    right
}
