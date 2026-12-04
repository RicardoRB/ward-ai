pub fn sets_true() -> bool {
    let mut flag = false;
    let was = if flag {
        flag = true;
        true
    } else {
        false
    };
    was
}

pub fn other_flag(other: bool) -> bool {
    let mut flag = true;
    let was = if other {
        flag = false;
        true
    } else {
        false
    };
    was && flag
}
