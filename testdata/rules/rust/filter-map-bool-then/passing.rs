use tokio_stream::StreamExt;

fn big(values: &[u32]) -> Vec<u32> {
    let a = values.iter().filter(|v| **v > 3).map(|v| *v * 2).collect();
    let b: Vec<u32> = values.iter().filter_map(|v| v.checked_mul(2)).collect();
    let note = "values.iter().filter_map(|v| (*v > 3).then(|| *v))";
    // values.iter().filter_map(|v| (*v > 3).then(|| *v))
    let _ = (b, note);
    a
}

fn eager_call(values: &[u32], log: &mut Vec<u32>) -> Vec<u32> {
    let a: Vec<u32> = values.iter().filter_map(|v| (*v > 1).then_some(costly(*v))).collect();
    let b: Vec<u32> = values.iter().filter_map(|v| (*v > 1).then_some(log.len() as u32 + *v)).collect();
    let c: Vec<String> = values.iter().filter_map(|v| (*v > 1).then_some(format!("{v}"))).collect();
    let d: Vec<u32> = values.iter().filter_map(|v| (*v > 0).then_some(values[*v as usize])).collect();
    a
}

// A `Stream` has `filter_map` too, and it is not an iterator.
async fn streamed(events: Events) {
    let stream = stream::iter(vec![1, 2, 3]);
    let kept = stream.filter_map(|v| (v > 1).then_some(v));
    let _ = events.filter_map(|v| (v > 1).then_some(v));
    let _ = tokio_stream::iter(1..4).map(double).filter_map(|v| (v > 1).then_some(v));
}
