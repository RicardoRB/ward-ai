fn render(tera: &mut Tera, hb: &Handlebars) {
    let text = std::env::args().nth(1).unwrap();
    let out = Tera::one_off(&text, &Context::new(), true);
    tera.add_raw_template("page", &text).unwrap();
    let page = hb.render_template(&text, &());
}
