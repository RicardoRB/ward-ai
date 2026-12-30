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
