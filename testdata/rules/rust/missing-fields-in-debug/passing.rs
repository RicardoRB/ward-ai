use std::fmt;
use std::marker::PhantomData;

struct Foo {
    data: String,
    hidden_data: i32,
}

impl fmt::Debug for Foo {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Foo")
            .field("data", &self.data)
            .finish_non_exhaustive()
    }
}

struct Bar {
    a: i32,
    b: i32,
    marker: PhantomData<u8>,
}

impl fmt::Debug for Bar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bar").field("a", &self.a).field("b", &self.b).finish()
    }
}

struct Wrapper {
    inner: Vec<u8>,
    extra: u8,
}

impl fmt::Debug for Wrapper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Wrapper").field("len", &self.inner.len()).field("extra", &self.extra).finish()
    }
}

struct Pair {
    a: i32,
    b: i32,
}

impl fmt::Debug for Pair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { a, .. } = self;
        f.debug_struct("Pair").field("a", a).field("b", &self.b).finish()
    }
}

struct Plain {
    a: i32,
    b: i32,
}

impl fmt::Debug for Plain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Plain({})", self.a)
    }
}

#[derive(Debug)]
struct Derived {
    a: i32,
}
