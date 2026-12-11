struct Pair(u8, u8);
struct Named {
    first: u8,
}

fn build() -> Pair {
    Pair(1, 2)
}

fn partial(base: Pair) -> Pair {
    Pair { 0: 9, ..base }
}

fn named() -> Named {
    Named { first: 1 }
}

fn text() -> &'static str {
    "Pair { 0: 1, 1: 2 }"
}
// Pair { 0: 1, 1: 2 }
