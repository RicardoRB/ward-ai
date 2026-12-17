fn glue(parts: Vec<&str>) -> String {
    parts.into_iter().collect::<String>()
}

fn comma(parts: Vec<&str>) -> String {
    parts.into_iter().collect::<Vec<_>>().join(",")
}

fn text() -> &'static str {
    ".collect::<Vec<_>>().join(\"\")"
}
// .collect::<Vec<_>>().join("")
