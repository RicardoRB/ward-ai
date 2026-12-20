fn next(items: Vec<u32>) -> Vec<u32> {
    items.into_iter().map(|x| x + 1).collect()
}

fn small(items: Vec<u32>) -> Vec<u32> {
    items.into_iter().filter_map(|x| if x < 3 { Some(x) } else { None }).collect()
}

fn text() -> &'static str {
    ".filter_map(|x| Some(x))"
}
// .filter_map(|x| Some(x))

fn parse(text: &str) -> Option<u32> {
    text.parse().ok()
}

fn parsed(lines: Vec<&str>) -> Vec<u32> {
    lines.into_iter().filter_map(|line| Some(parse(line)?)).collect()
}

fn doubled(lines: Vec<&str>) -> Vec<u32> {
    lines.into_iter().filter_map(|line| Some(parse(line)? * 2)).collect()
}

fn sum_pairs(lines: Vec<&str>) -> Vec<u32> {
    lines.into_iter().filter_map(|line| Some(parse(line)? + parse(line)?)).collect()
}

fn checked(lines: Vec<&str>) -> Vec<u32> {
    let kept = lines.iter().map(|line| line.trim()).collect::<Vec<_>>();
    kept.into_iter().filter_map(|line| Some(parse(line)?)).collect()
}
