pub struct View<'a, T: 'a> {
    pub item: &'a T,
}

pub struct Slots<'s, M: 's> {
    matcher: &'s mut M,
}
