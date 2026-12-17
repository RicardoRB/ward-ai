use std::rc::Rc;

fn share() {
    let shared = Rc::new(5);
    let again = Rc::clone(&shared);
    let text = String::from("a");
    let copy = text.clone();
}

// let a = Rc::new(1); a.clone(); in a comment
const NOTE: &str = "let a = Rc::new(1); a.clone();";
