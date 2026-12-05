pub fn first() {
    const B: u32 = 2;
    fn inner() {}
    let a = 1;
    let _ = a + B;
    inner();
}

pub fn second() {
    let a = 1;
    macro_rules! twice {
        ($x:expr) => {
            $x * 2
        };
    }
    let _ = twice!(a);
}
