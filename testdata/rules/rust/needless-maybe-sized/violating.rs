pub fn show<T: Sized + ?Sized>(value: &T) -> usize {
    std::mem::size_of_val(value)
}

pub fn hide<T: ?Sized + Sized>(value: &T) -> usize {
    std::mem::size_of_val(value)
}
