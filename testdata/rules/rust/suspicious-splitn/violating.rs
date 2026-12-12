fn parts(text: &str) {
    let none = text.splitn(0, ',').count();
    let whole = text.rsplitn(1, ',').count();
}
