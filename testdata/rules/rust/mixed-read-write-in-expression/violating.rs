struct Pair {
    left: i32,
    right: i32,
}

fn take(a: i32, b: i32) -> i32 {
    a + b
}

fn sum(x: &mut i32, items: &mut Vec<i32>, flag: bool) {
    let a = { *x = 1; 1 };
    let mut y = 0;
    let b = { y = 1; 1 } + y;
    let c = y + { y = 2; 2 };
    let d = take({ y = 3; 1 }, y);
    let e = [{ y = 4; 1 }, y];
    let f = ({ y = 5; 1 }, y);
    let g = Pair { left: { y = 6; 1 }, right: y };
    let h = take(if flag { y = 7; 1 } else { 2 }, y);
    let i = y + { y += 1; 1 };
    let j = items.insert(y as usize, { y = 8; 1 });
    let k = take(take({ y = 9; 1 }, 0), y);
}
