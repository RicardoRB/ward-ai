use std::fmt::Debug;

pub type Plain<T> = Vec<T>;

pub trait Holder {
    type Item: Debug;
}

pub struct Both<T: Debug>(pub T);
