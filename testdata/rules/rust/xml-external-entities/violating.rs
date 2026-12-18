fn parse(text: &str) {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        entity_resolver: Some(&|_public, uri| read_entity(uri)),
        ..roxmltree::ParsingOptions::default()
    };
    let _ = roxmltree::Document::parse_with_options(text, options);
}
