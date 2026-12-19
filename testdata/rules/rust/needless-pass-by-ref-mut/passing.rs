struct Counter {
    total: u32,
}

fn bump(counter: &mut Counter) {
    counter.total += 1;
}

fn push_one(values: &mut Vec<u32>) {
    values.push(1);
}

fn reborrow(values: &mut Vec<u32>) {
    push_one(values);
}

fn explicit_reborrow(values: &mut Vec<u32>) {
    push_one(&mut *values);
}

fn assigned(slot: &mut u32) {
    *slot = 7;
}

fn sorted(values: &mut [u32]) -> u32 {
    values.sort();
    values[0]
}

fn through_macro(text: &mut String) {
    println!("{text}");
}

fn in_closure(values: &mut Vec<u32>) -> impl FnMut() + '_ {
    move || values.push(1)
}

fn shared(values: &Vec<u32>) -> usize {
    values.len()
}

fn unused(_ignored: &mut Vec<u32>) {}

pub fn exported(values: &mut Vec<u32>) -> usize {
    values.len()
}

trait Visitor {
    fn visit(&self, value: &mut u32) -> u32;
}

impl Visitor for Counter {
    fn visit(&self, value: &mut u32) -> u32 {
        *value
    }
}

fn pointer_target(values: &mut Vec<u32>) -> usize {
    values.len()
}

fn as_pointer() -> fn(&mut Vec<u32>) -> usize {
    pointer_target
}
