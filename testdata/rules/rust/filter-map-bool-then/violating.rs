fn big(values: &[u32]) -> Vec<u32> {
    values.iter().filter_map(|v| (*v > 3).then(|| *v * 2)).collect()
}
fn small(values: &[u32]) -> Vec<u32> {
    values.iter().filter_map(|v| (*v < 3).then_some(*v)).collect()
}

fn pure_arguments(values: &[String], extra: &String) -> Vec<String> {
    values.iter().filter_map(|v| (!v.is_empty()).then_some(v.clone())).collect()
}

fn wrapped(values: &[u32]) -> Vec<Option<u32>> {
    values.iter().filter_map(|v| (*v > 1).then_some(Some(*v))).collect()
}

fn lazy_call(values: &[u32]) -> Vec<u32> {
    values.iter().filter_map(|v| (*v > 1).then(|| costly(*v))).collect()
}

fn chained(values: &[u32], more: impl Iterator<Item = u32>) {
    let _ = (0..10).filter_map(|v| (v > 1).then_some(v));
    let _ = values.iter().map(double).filter_map(|v| (v > 1).then_some(v));
    let _ = more.filter_map(|v| (v > 1).then_some(v));
    let doubled = values.iter().copied();
    let _ = doubled.filter_map(|v| (v > 1).then_some(v));
}

fn shown_by_the_file<I: Iterator<Item = u32>>(source: I, text: &str, map: &BTreeMap<u32, u32>, re: &Regex) {
    let _ = std::fs::read_dir(text).unwrap().filter_map(|v| v.is_ok().then_some(1));
    let _ = std::env::args().skip(1).filter_map(|v| (!v.is_empty()).then_some(v));
    let _ = source.filter_map(|v| (v > 1).then_some(v));
    let _ = map.range(1..).filter_map(|(k, _)| (*k > 1).then_some(k));
    let _ = text.rsplitn(2, ',').filter_map(|v| (!v.is_empty()).then_some(v));
    let _ = re.find_iter(text).filter_map(|v| (!v.is_empty()).then_some(v));
    let kept = re.sorted();
    let kept = kept.filter(|v| v.len() > 1);
    let kept = kept.filter_map(|v| (!v.is_empty()).then_some(v));
}
