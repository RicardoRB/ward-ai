fn weak() {
    let params = Params::new(4096, 1, 1, None).unwrap();
    let built = ParamsBuilder::new().m_cost(8).build().unwrap();
    let _ = (params, built);
}
