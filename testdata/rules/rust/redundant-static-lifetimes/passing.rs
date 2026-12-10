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
