//! The three option sets the Python and Swift format tests run each fixture with.

pub const VARIANTS: [(&str, [(&str, &str); 4]); 3] = [
    (
        "default",
        [
            ("indent-width", "4"),
            ("indent-style", "space"),
            ("line-width", "100"),
            ("max-blank-lines", "2"),
        ],
    ),
    (
        "narrow",
        [
            ("indent-width", "2"),
            ("indent-style", "space"),
            ("line-width", "40"),
            ("max-blank-lines", "1"),
        ],
    ),
    (
        "tabs",
        [
            ("indent-width", "8"),
            ("indent-style", "tab"),
            ("line-width", "60"),
            ("max-blank-lines", "0"),
        ],
    ),
];
