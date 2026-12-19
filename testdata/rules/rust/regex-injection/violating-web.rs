use regex::Regex;
use rocket::get;

#[get("/search/<pattern>")]
fn search(pattern: String) -> bool {
    let re = Regex::new(&pattern).unwrap();
    re.is_match("text")
}
