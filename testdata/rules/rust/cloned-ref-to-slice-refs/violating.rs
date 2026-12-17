fn call(name: String) {
    take(&[name.clone()]);
}

fn call_field(config: Config) {
    take_all(&[config.label.clone()]);
}
