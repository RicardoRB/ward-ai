fn render(tera: &mut Tera, hb: &Handlebars) {
    let text = std::env::args().nth(1).unwrap();
    let out = Tera::one_off("Hello {{ name }}", &Context::new(), true);
    tera.add_raw_template("page", "<p>{{ body }}</p>").unwrap();
    let page = hb.render_template("{{name}}", &text);
}

// Tera::one_off(&text, &Context::new(), true) in a comment
const NOTE: &str = "Tera::one_off(&text, &Context::new(), true)";
