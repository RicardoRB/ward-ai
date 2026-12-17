fn parts(text: &str, limit: usize) {
    let two = text.splitn(2, ',').count();
    let many = text.rsplitn(limit, ',').count();
    let all = text.split(',').count();
    let quoted = "text.splitn(0, ',')";
    // text.splitn(1, ',')
    let _ = (two, many, all, quoted);
}
