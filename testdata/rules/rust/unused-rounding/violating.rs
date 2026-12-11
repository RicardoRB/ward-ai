fn whole() -> f64 {
    1.0.floor() + 2.0_f64.ceil() + 3.0f64.round()
}
// stays high certainty: the receiver is a float literal
