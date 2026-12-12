fn setup(tera: &mut Tera, registry: &mut Handlebars) {
    tera.autoescape_on(vec![]);
    registry.register_escape_fn(handlebars::no_escape);
    let page = Tera::one_off("<p>{{ x }}</p>", &Context::new(), false);
}
