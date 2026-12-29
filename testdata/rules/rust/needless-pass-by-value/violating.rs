struct Report {
    title: String,
    lines: Vec<String>,
}

fn title_len(report: Report) -> usize {
    report.title.len()
}

fn count(names: Vec<String>) -> usize {
    names.len()
}

fn show(path: std::path::PathBuf) -> bool {
    path.exists()
}

fn first_word(text: String) -> usize {
    let view = &text;
    view.len()
}

fn total(map: std::collections::HashMap<String, u32>) -> u32 {
    map.values().sum()
}

async fn measured(names: Vec<String>) -> usize {
    names.len()
}

async fn measures() -> usize {
    measured(Vec::new()).await
}
