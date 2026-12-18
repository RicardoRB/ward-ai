pub fn consume(text: String) -> usize {
    text.len()
}

pub struct Pair {
    pub first: String,
    pub second: String,
}

pub struct Guard {
    pub name: String,
}

impl Drop for Guard {
    fn drop(&mut self) {}
}

pub fn consume_pair(pair: Pair) -> usize {
    pair.first.len() + pair.second.len()
}

pub fn read_after(name: String) -> usize {
    let copy = consume(name.clone());
    copy + name.len()
}

pub fn field_then_whole(pair: Pair) -> usize {
    let first = consume(pair.first.clone());
    first + consume_pair(pair)
}

pub fn field_then_same_field(pair: Pair) -> usize {
    let first = consume(pair.first.clone());
    first + pair.first.len()
}

pub fn field_of_a_type_with_drop(guard: Guard) -> usize {
    consume(guard.name.clone())
}

pub fn field_behind_a_reference(pair: &Pair) -> usize {
    consume(pair.first.clone())
}

pub fn loop_goes_on(name: String, limit: usize) -> usize {
    let mut total = 0;
    while total < limit {
        total += consume(name.clone());
    }
    total
}

pub fn view_still_live(name: String) -> usize {
    let words = name.split_whitespace();
    let copy = consume(name.clone());
    copy + words.count()
}

pub fn stored_in_a_list(name: String) -> usize {
    let mut seen: Vec<&String> = Vec::new();
    seen.push(&name);
    let copy = consume(name.clone());
    copy + seen.len()
}

pub fn closure_still_live(name: String) -> usize {
    let show = || name.len();
    let copy = consume(name.clone());
    copy + show()
}

pub fn read_on_the_other_path(name: String, flag: bool) -> usize {
    let copy = consume(name.clone());
    if flag { copy + name.len() } else { copy }
}

pub fn read_in_a_macro_after(name: String) -> String {
    let copy = consume(name.clone());
    format!("{copy}{name}")
}

pub fn clone_inside_a_closure(name: String) -> impl Fn() -> usize {
    move || consume(name.clone())
}

impl Pair {
    pub fn first_of(&self) -> String {
        self.first.clone()
    }

    pub fn into_both(self) -> (String, usize) {
        let first = self.first.clone();
        (first, consume_pair(self))
    }
}

pub struct Config {
    pub name: String,
    pub tags: Vec<String>,
}

fn defaults(name: &String) -> Config {
    Config { name: name.clone(), tags: Vec::new() }
}

pub fn struct_update(name: String) -> Config {
    Config { name: name.clone(), ..defaults(&name) }
}
