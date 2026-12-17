struct Pair {
    left: i32,
    right: i32,
}

fn take(a: i32, b: i32) -> i32 {
    a + b
}

fn sum(items: &mut Vec<i32>, flag: bool) {
    let mut y = 0;
    let a = { y = 1; 1 } + 1;
    let b = take({ y = 2; 1 }, 5);
    let c = { y = 3; true } && flag;
    let d = take({ y = 4; 1 }, { y = 5; 2 });
    let e = take({ let y = 6; y }, y);
    let f = take({ y = 7; 1 }, { let y = 8; y });
    let g = |q: i32| q;
    let h = take({ y = 9; 1 }, g(1));
    y = 10;
    let i = y + 1;
    let j = Pair { left: 1, right: y };
    let k = [y, 2];
    let l = take({ items.push(1); 1 }, y);
    let m = take(Pair { left: 1, right: 2 }.left, { y = 11; 1 });
}
