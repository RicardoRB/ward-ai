mod shapes {
    mod circle {
        pub fn area() {}
    }
}

// mod shapes { mod shapes {} }
pub fn described() -> &'static str {
    "mod shapes { mod shapes {} }"
}
