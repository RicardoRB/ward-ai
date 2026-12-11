use std::hash::{Hash, Hasher};

fn feed<H: Hasher>(state: &mut H) {
    ().hash(state);
}
