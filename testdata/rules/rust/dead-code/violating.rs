fn helper() -> u8 {
    1
}

const LIMIT: u8 = 3;

struct Unused;

pub fn exported() -> u8 {
    2
}

pub(crate) fn crate_private() {}

mod docs_only {
    #![cfg_attr(docsrs, doc(hidden))]
    fn shown_only_in_docs() {}
}

fn open(path: &str) -> usize {
    path.len()
}

fn other(path: &str) -> usize {
    path.len() + 1
}

struct Hooks {
    open: fn(&str) -> usize,
}

pub fn hooks() -> Hooks {
    Hooks { open: other }
}

pub fn call(hooks: &Hooks) -> usize {
    (hooks.open)("a")
}

fn not_named_in_any_attribute() {}

extern "C" {
    fn unused_foreign();
}

fn only_tested() {}

const NAMED_BY_NO_MACRO: &str = "n";

pub fn answers() -> Vec<u8> {
    vec![json!(false)]
}

#[cfg(test)]
mod tests {
    #[test]
    fn t() {
        super::only_tested();
    }
}

macro_rules! wrap {
    ($($t:tt)*) => {
        somewhere::outside! { $($t)* }
    };
}

fn not_wrapped() {}

wrap! {
    fn wraps() {}
}

const UNJOINED: &str = "/a";

pub fn routes() {
    somewhere::paste! { [<ROCKET_ a>]; }
}

const UNCAPTURED: &str = "failed";

#[doc = "{UNCAPTURED}"]
pub struct Failed;

fn not_named_with_a_feature() {}

#[cfg(feature = "full")]
mod full {
    pub fn go() {}
}
