fn record(log: &mut Vec<u32>, value: u32) {
    log.push(value);
}

fn count(log: &mut Vec<u32>, value: u32) -> usize {
    log.push(value);
    log.len()
}

fn pass_on(log: &mut Vec<u32>, value: u32) {
    record(log, value);
}

fn take_all(log: &mut Vec<u32>) -> Vec<u32> {
    std::mem::take(log)
}

pub trait Collect {
    fn collect_into(&self, log: &mut Vec<u32>);
}

pub fn read_after_the_call() -> usize {
    let mut log = Vec::new();
    record(&mut log, 1);
    log.len()
}

pub fn callee_reads() -> usize {
    let mut log = Vec::new();
    count(&mut log, 1)
}

pub fn callee_hands_it_on() -> u32 {
    let mut log = Vec::new();
    pass_on(&mut log, 1);
    0
}

pub fn callee_takes_it() -> usize {
    let mut log = Vec::new();
    log.push(1);
    take_all(&mut log).len()
}

pub fn through_a_trait(items: &dyn Collect) -> u32 {
    let mut log = Vec::new();
    items.collect_into(&mut log);
    0
}

pub fn handed_by_shared_reference() -> u32 {
    let mut log: Vec<u32> = Vec::new();
    log.push(1);
    let borrowed = &log;
    borrowed.len() as u32
}

pub fn handed_to_a_function_of_another_file() -> u32 {
    let mut log = Vec::new();
    crate::elsewhere::fill(&mut log);
    0
}
