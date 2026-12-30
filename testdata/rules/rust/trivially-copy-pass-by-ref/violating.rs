fn double(value: &u32) -> u32 {
    *value * 2
}

fn pick(flag: &bool, letter: &'static char, ratio: &f64) -> bool {
    *flag && *letter == 'a' && *ratio > 1.0
}

struct Meter;

impl Meter {
    fn scale(&self, factor: &i64) -> i64 {
        *factor
    }
}

fn other<'a>(value: &u32, held: &'a Holder) -> &'a u32 {
    log(*value);
    &held.field
}

impl Table {
    fn looked_up(&self, id: &u32) -> Option<&String> {
        self.items.get(id)
    }

    fn indexed(&self, index: &u32) -> &String {
        &self.names()[index.count_ones() as usize]
    }
}
