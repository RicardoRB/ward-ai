pub fn first() -> Option<i32> {
    let mut iter = [1, 2, 3].into_iter().peekable();
    iter.peek().copied()
}

pub fn unknown(mut stream: Stream) -> usize {
    stream.by_ref().peekable().peek().map_or(0, |_| 1)
}
