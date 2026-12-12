use std::fmt::Write;

fn join(items: &[u32]) -> String {
    let mut text = items.iter().fold(String::new(), |mut out, item| {
        let _ = write!(out, "{item},");
        out
    });
    let parts: Vec<String> = items.iter().map(|item| format!("{item}")).collect();
    text.push_str(&parts.concat());
    let note = "items.iter().map(|item| format!(\"{item}\")).collect::<String>()";
    // items.iter().map(|item| format!("{item}")).collect::<String>()
    let _ = note;
    text
}
