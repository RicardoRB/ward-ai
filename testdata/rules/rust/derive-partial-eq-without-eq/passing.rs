#[derive(Debug, PartialEq, Eq)]
struct Id(u32);

#[derive(Clone, PartialOrd)]
struct Weight(f64);

#[derive(Debug)]
struct Plain;

// #[derive(PartialEq)] struct Comment;
const TEXT: &str = "#[derive(PartialEq)] struct Text;";
