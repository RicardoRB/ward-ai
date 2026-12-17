#[path = "one.rs"]
mod first;

#[path = "two.rs"]
mod second;

mod third;

mod inline {
    pub const NAME: &str = "#[path = \"one.rs\"]";
    // #[path = "one.rs"]
}
