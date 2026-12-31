fn shadow(value: u32) -> u32 {
    let value = value;
    value + 1
}

fn counted(total: u32) {
    let step = 2;
    {
        let total = total;
        let step = step;
    }
}

fn again(name: String) {
    {
        let name = name.clone();
        let name = name;
    }
}

fn in_loop(names: Vec<String>) {
    for name in names {
        let name = name;
    }
}

#[derive(Clone, Copy)]
struct Point(u8, u8);

fn copies(pair: (u8, u8), limit: Option<u32>, at: Point) {
    {
        let pair = pair;
        let limit = limit;
        let at = at;
    }
}

fn around_a_nested_function(count: u32) {
    fn helper(count: String) {}
    {
        let count = count;
    }
}
