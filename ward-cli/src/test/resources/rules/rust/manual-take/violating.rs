pub fn first() -> bool {
    let mut flag = true;
    let was = if flag {
        flag = false;
        true
    } else {
        false
    };
    was
}
