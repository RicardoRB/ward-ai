struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {}
}

struct Handle<T>(T);

impl<T> Drop for Handle<T> {
    fn drop(&mut self) {}
}
