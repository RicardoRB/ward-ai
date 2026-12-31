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
