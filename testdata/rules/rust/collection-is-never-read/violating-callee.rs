use std::collections::HashMap;

fn record(log: &mut Vec<u32>, value: u32) {
    log.push(value);
    log.push(value + 1);
}

fn remember(seen: &mut HashMap<u32, u32>, key: u32) {
    seen.insert(key, 1);
}

struct Sink;

impl Sink {
    fn note(&self, log: &mut Vec<u32>, value: u32) {
        log.push(value);
    }
}

pub fn through_a_function() -> u32 {
    let mut log = Vec::new();
    record(&mut log, 1);
    record(&mut log, 2);
    3
}

pub fn through_a_map() -> usize {
    let mut seen = HashMap::new();
    remember(&mut seen, 4);
    1
}

pub fn through_a_method(sink: &Sink) -> u32 {
    let mut log = Vec::new();
    sink.note(&mut log, 5);
    0
}
