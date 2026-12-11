fn blank() -> bool {
    "".is_empty() || "abc".is_empty()
}
// stays high certainty: the receiver is a string literal
