pub fn real(mut a: i32, mut b: i32) {
    let t = a;
    a = b;
    b = t;
}

pub fn different(mut a: i32, mut b: i32) {
    a = b;
    b = a + 1;
}

pub fn apart(mut a: i32, mut b: i32, c: i32) {
    a = b;
    let d = c;
    b = a;
}

pub fn same(mut a: i32) {
    a = a;
    a = a;
}

pub fn indexed(v: &mut [i32]) {
    v[0] = v[1];
    v[1] = v[0];
}

pub fn declared(a: i32, b: i32) {
    let x = b;
    let y = x;
}

pub fn swapped(a: &mut i32, b: &mut i32) {
    std::mem::swap(a, b);
}
