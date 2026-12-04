pub struct Owned<'a, T: 'a>(pub T, pub &'a str);

pub struct Unsized<'a, T: 'a + ?Sized>(pub &'a T);

pub struct Plain<'a, T>(pub &'a T);

pub struct Projected<'a, T: 'a + Iterator>(pub &'a T::Item);

pub struct Higher<'a, T: 'a>(pub Box<dyn for<'b> Fn(&'b T)>, pub &'a str);

pub struct Lifetimes<'a, 'b: 'a>(pub &'a &'b str);

pub struct Static<T: 'static>(pub T);
