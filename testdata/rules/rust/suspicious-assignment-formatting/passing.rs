fn sums(mut total: i32, step: i32, mut flag: bool, other: bool) -> i32 {
    total -= step;
    total = -step;
    total =-step;
    total = - step;
    flag = !other;
    if flag { total } else { 0 }
}

// total =- step in a comment
const NOTE: &str = "total =- step";
