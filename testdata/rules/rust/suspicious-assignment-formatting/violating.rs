fn sums(mut total: i32, step: i32, mut flag: bool, other: bool) -> i32 {
    total =- step;
    flag =! other;
    if flag { total } else { 0 }
}
