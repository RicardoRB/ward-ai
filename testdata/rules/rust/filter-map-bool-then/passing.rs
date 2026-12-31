fn big(values: &[u32]) -> Vec<u32> {
    let a = values.iter().filter(|v| **v > 3).map(|v| *v * 2).collect();
    let b: Vec<u32> = values.iter().filter_map(|v| v.checked_mul(2)).collect();
    let note = "values.iter().filter_map(|v| (*v > 3).then(|| *v))";
    // values.iter().filter_map(|v| (*v > 3).then(|| *v))
    let _ = (b, note);
    a
}

// A `Stream` has `filter_map` too, and it is not an iterator.
async fn streamed(events: Events) {
    let stream = stream::iter(vec![1, 2, 3]);
    let kept = stream.filter_map(|v| (v > 1).then_some(v));
    let _ = events.filter_map(|v| (v > 1).then_some(v));
    let _ = tokio_stream::iter(1..4).map(double).filter_map(|v| (v > 1).then_some(v));
}
