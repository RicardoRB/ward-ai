pub fn unstable(mut values: Vec<u32>) -> Vec<u32> {
    values.sort_unstable();
    values
}

pub fn strings(mut values: Vec<String>) -> Vec<String> {
    values.sort();
    values
}

pub fn pairs(mut values: Vec<(u8, String)>) -> Vec<(u8, String)> {
    values.sort();
    values
}

pub fn by_key(mut values: Vec<u32>) -> Vec<u32> {
    values.sort_by_key(|value| std::cmp::Reverse(*value));
    values
}

pub struct Queue;

impl Queue {
    pub fn sort(&mut self) {}
}

pub fn own(queue: &mut Queue) {
    queue.sort();
}

pub fn unknown(values: &mut Missing) {
    values.sort();
}
