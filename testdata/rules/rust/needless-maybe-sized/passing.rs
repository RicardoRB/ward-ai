pub fn show<T: ?Sized>(value: &T) -> usize {
    std::mem::size_of_val(value)
}

pub fn sized<T: Sized + Clone>(value: &T) -> T {
    let text = "T: Sized + ?Sized";
    // T: Sized + ?Sized
    let _ = text;
    value.clone()
}
