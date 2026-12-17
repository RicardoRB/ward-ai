fn names(value: Option<u8>, items: &[u8]) -> u8 {
    let [first, rest @ ..] = items else { return 0 };
    let _ = rest;
    match value {
        whole @ Some(_) => whole.unwrap_or(*first),
        other => other.unwrap_or(0),
    }
}

// whole @ _ in a comment
const NOTE: &str = "whole @ _";
