pub const NAME: &str = "ward";
pub static LABEL: &str = "gate";
trait Named {
    const NAME: &'static str;
}
struct A;
impl Named for A {
    const NAME: &'static str = "a";
}
impl A {
    const OWN: &'static str = "o";
}

// pub const NAME: &'static str = "ward";
pub const WARD_1032_IN_A_STRING: &str = r##"pub const NAME: &'static str = "ward";"##;
