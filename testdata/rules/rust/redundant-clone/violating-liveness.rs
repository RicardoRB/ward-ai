pub fn consume(text: String) -> usize {
    text.len()
}

pub struct Pair {
    pub first: String,
    pub second: String,
}

pub fn consume_pair(pair: Pair) -> usize {
    pair.first.len() + pair.second.len()
}

pub fn after_reading(name: String) -> usize {
    let length = name.len();
    length + consume(name.clone())
}

pub fn after_a_borrow_ended(name: String) -> usize {
    let view = &name;
    let size = view.len();
    size + consume(name.clone())
}

pub fn named_before(name: String) -> usize {
    let shown = format!("{name}");
    shown.len() + consume(name.clone())
}

pub fn field_of_a_local(pair: Pair) -> usize {
    consume(pair.first.clone()) + pair.second.len()
}

pub fn field_then_other_field(pair: Pair) -> usize {
    let second = consume(pair.second.clone());
    second + consume(pair.first.clone())
}

pub fn leaves_the_loop(name: String, limit: usize) -> usize {
    let mut seen = 0;
    loop {
        seen += 1;
        if seen > limit {
            return consume(name.clone());
        }
    }
}

pub fn breaks_after_it(name: String) -> usize {
    let mut total = 0;
    while total < 10 {
        total += 1;
        if total == 5 {
            total += consume(name.clone());
            break;
        }
    }
    total
}

pub fn only_on_one_path(name: String, flag: bool) -> usize {
    if flag {
        return consume(name.clone());
    }
    name.len()
}

impl Pair {
    pub fn into_first(self) -> String {
        self.first.clone()
    }
}

pub fn after_a_closure_was_consumed(base: String, names: Vec<String>) -> usize {
    let total = names.into_iter().map(|_| base.clone().len()).sum::<usize>();
    total + consume(base.clone())
}

pub fn beside_a_move_closure(base: String, other: String) -> usize {
    let size = move || other.len();
    consume(base.clone()) + size()
}
