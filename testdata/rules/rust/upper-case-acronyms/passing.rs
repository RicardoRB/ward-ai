pub struct Http;

pub struct Id;

pub enum Method {
    Get,
    Post,
}

pub trait Api {}

pub type Url = String;

// struct HTTP;
pub fn described() -> &'static str {
    "struct HTTP;"
}
