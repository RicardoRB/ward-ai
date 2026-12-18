use regex::Regex;
use rocket::get;

#[get("/search")]
fn search(limit: u32) -> bool {
    let re = Regex::new("^a+$").unwrap();
    re.is_match(&limit.to_string())
}
