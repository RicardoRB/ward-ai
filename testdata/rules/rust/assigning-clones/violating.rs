fn refresh(mut target: String, source: &String) -> String {
    target = source.clone();
    target = source.to_owned();
    target
}

struct Buffers {
    lines: Vec<String>,
    path: PathBuf,
}

fn reuse(buffers: &mut Buffers, lines: &Vec<String>, path: &Path) {
    buffers.lines = lines.clone();
    buffers.path = path.to_owned();
}

fn made(value: u32, source: &String, held: &mut Option<String>, from: &Option<String>) {
    let mut shown = value.to_string();
    shown = source.clone();
    let mut label = format!("{value}");
    label = source.clone();
    *held = from.clone();
}
