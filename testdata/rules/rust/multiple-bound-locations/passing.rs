fn show<T: Clone>(value: T) -> T {
    value
}

fn pair<T: Clone, U>(a: T, b: U) -> (T, U)
where
    U: Copy,
{
    (a.clone(), b)
}

// fn show<T: Clone>(value: T) where T: Copy {}
const TEXT: &str = "fn show<T: Clone>(value: T) where T: Copy {}";
