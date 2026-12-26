struct Counter {
    total: u32,
}

fn read_total(counter: &mut Counter) -> u32 {
    counter.total
}

fn first(values: &mut Vec<u32>) -> Option<u32> {
    values.first().copied()
}

fn length(values: &mut [u32]) -> usize {
    values.len()
}

fn shown(text: &mut String) -> usize {
    let view = &*text;
    view.len()
}

impl Counter {
    fn peek(&self, other: &mut Counter) -> u32 {
        self.total + other.total
    }
}
