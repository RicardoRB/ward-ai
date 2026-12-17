fn strong() {
    let params = Params::new(19456, 2, 1, None).unwrap();
    let built = ParamsBuilder::new().m_cost(65536).build().unwrap();
    let variable = Params::new(memory, 2, 1, None).unwrap();
    let _ = (params, built, variable);
}

fn notes() {
    let note = "Params::new(8, 1, 1, None)";
    // Params::new(8, 1, 1, None)
    let _ = note;
}
