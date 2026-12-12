fn setup(tera: &mut Tera, registry: &mut Handlebars) {
    tera.autoescape_on(vec![".html"]);
    registry.register_escape_fn(handlebars::html_escape);
    let page = Tera::one_off("<p>{{ x }}</p>", &Context::new(), true);
}

// tera.autoescape_on(vec![]);
const NOTE: &str = "tera.autoescape_on(vec![])";
