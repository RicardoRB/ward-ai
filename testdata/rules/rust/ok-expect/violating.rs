pub fn read(r: Result<i32, String>) -> i32 {
    r.ok().expect("a number")
}

fn bounded<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
    result.ok().expect("a value")
}

fn clause<T, E>(result: Result<T, E>) -> T
where
    E: Debug,
{
    result.ok().expect("a value")
}

fn unknown(socket: &Socket) {
    socket.connect().ok().expect("connected");
}

fn standard<T, E: std::error::Error>(result: Result<T, E>) -> T {
    result.ok().expect("value")
}
