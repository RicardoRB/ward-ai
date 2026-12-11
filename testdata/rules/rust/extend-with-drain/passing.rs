fn merge(target: &mut Vec<u32>, other: &mut Vec<u32>) {
    target.append(other);
}

fn partial(target: &mut Vec<u32>, other: &mut Vec<u32>) {
    target.extend(other.drain(1..));
}

fn text() -> &'static str {
    "target.extend(other.drain(..))"
}
// target.extend(other.drain(..))
