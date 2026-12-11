fn merge(target: &mut Vec<u32>, other: &mut Vec<u32>) {
    target.extend(other.drain(..));
}
