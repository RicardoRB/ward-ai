fn refresh(mut target: String, source: &String) -> String {
    target.clone_from(source);
    let copy = source.clone();
    let text = "target = source.clone();";
    // target = source.clone();
    let _ = (copy, text);
    target
}

struct Walker {
    ignore: Ignore,
    detection: BinaryDetection,
}

fn derived(walker: &mut Walker, ignore: &Ignore, detection: &BinaryDetection) {
    walker.ignore = ignore.clone();
    walker.detection = detection.clone();
}
