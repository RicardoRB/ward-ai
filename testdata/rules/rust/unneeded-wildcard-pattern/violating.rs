pub fn first(t: (u32, u32, u32)) -> u32 {
    let (a, _, ..) = t;
    a
}

pub fn last(t: (u32, u32, u32)) -> u32 {
    let (.., _, c) = t;
    c
}

pub fn wrapped(o: Option<(u32, u32)>) -> bool {
    matches!(o, Some((_, ..)))
}
