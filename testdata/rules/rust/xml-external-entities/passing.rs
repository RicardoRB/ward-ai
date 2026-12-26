fn plain(text: &str) {
    let _ = roxmltree::Document::parse(text);
}

fn with_dtd(text: &str) {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..roxmltree::ParsingOptions::default()
    };
    let _ = roxmltree::Document::parse_with_options(text, options);
}

fn no_resolver(text: &str) {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        entity_resolver: None,
        nodes_limit: 1000,
    };
    let _ = roxmltree::Document::parse_with_options(text, options);
}

struct Other {
    entity_resolver: Option<u32>,
}

fn unrelated() -> Other {
    Other { entity_resolver: Some(1) }
}
