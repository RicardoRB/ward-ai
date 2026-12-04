pub struct First;

impl First {
    pub fn a(&self) {}
}

impl First {
    pub fn b(&self) {}
}

pub struct Second<T>(T);

impl<T> Second<T> {
    pub fn a(&self) {}
}

impl<T> Second<T> {
    pub fn b(&self) {}
}

impl<T> Second<T> {
    pub fn c(&self) {}
}
