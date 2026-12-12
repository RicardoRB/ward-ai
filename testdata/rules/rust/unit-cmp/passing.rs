fn same(value: ()) -> bool {
    let other = ();
    value == other
}

fn number(value: u32) -> bool {
    value == 0
}

fn text() -> &'static str {
    "value == ()"
}
// value == ()
