pub struct Shared<'a, T: 'a>(pub &'a T);

pub struct Placed<'a, T>(pub &'a T)
where
    T: 'a;

pub struct Both<'a, T: 'a + Clone>(pub &'a T);

pub enum Choice<'a, T: 'a> {
    One(&'a T),
    Many(Vec<&'a mut T>),
}

pub struct Slice<'a, T: 'a>(pub &'a [T]);

pub struct Callback<'a, T: 'a>(pub Box<dyn Fn(&'a T)>);
