use std::io;

fn read_number() -> i32 {
    let mut text = String::new();
    io::stdin().read_line(&mut text).unwrap();
    text.trim().parse().unwrap()
}

fn read_text() -> String {
    let mut text = String::new();
    io::stdin().read_line(&mut text).unwrap();
    text
}

fn other() -> i32 {
    let mut text = String::new();
    io::stdin().read_line(&mut text).unwrap();
    let other = "12";
    other.parse().unwrap()
}

fn notes() {
    let note = "stdin().read_line(&mut s); s.parse()";
    // stdin().read_line(&mut s); s.parse()
    let _ = note;
}
