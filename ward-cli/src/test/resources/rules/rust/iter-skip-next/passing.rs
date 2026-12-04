pub fn second_of_slice(v: &[i32]) -> Option<&i32> {
    v.iter().nth(1)
}

pub fn skip_then_collect(v: &[i32]) -> Vec<&i32> {
    v.iter().skip(1).collect()
}

pub fn skip_then_take(v: &[i32]) -> Option<&i32> {
    v.iter().skip(1).take(1).next()
}

pub struct Window {
    start: usize,
}

impl Window {
    pub fn skip(&self, n: usize) -> Window {
        Window { start: self.start + n }
    }

    pub fn next(&self) -> usize {
        self.start
    }

    pub fn run(&self) -> usize {
        self.skip(1).next()
    }
}

pub fn unknown_receiver<T: Skipper>(t: T) -> usize {
    t.skip(1).next()
}

pub trait Skipper {
    fn skip(&self, n: usize) -> Window;
}
