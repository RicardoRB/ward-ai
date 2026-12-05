//! The autofill tokens an `autocomplete` value may hold, as Biome 2.5.15's `useValidAutocomplete`
//! lists them.

const VALID_VALUES: &[&str] = &[
    "additional-name",
    "address-level1",
    "address-level2",
    "address-level3",
    "address-level4",
    "address-line1",
    "address-line2",
    "address-line3",
    "bday",
    "bday-day",
    "bday-month",
    "bday-year",
    "cc-additional-name",
    "cc-csc",
    "cc-exp",
    "cc-exp-month",
    "cc-exp-year",
    "cc-family-name",
    "cc-given-name",
    "cc-name",
    "cc-number",
    "cc-type",
    "country",
    "country-name",
    "current-password",
    "email",
    "family-name",
    "given-name",
    "honorific-prefix",
    "honorific-suffix",
    "impp",
    "language",
    "name",
    "new-password",
    "nickname",
    "off",
    "on",
    "one-time-code",
    "organization",
    "organization-title",
    "photo",
    "postal-code",
    "sex",
    "street-address",
    "tel",
    "tel-area-code",
    "tel-country-code",
    "tel-extension",
    "tel-local",
    "tel-national",
    "transaction-amount",
    "transaction-currency",
    "url",
    "username",
    "webauthn",
];

const BILLING_AND_SHIPPING_ADDRESS: &[&str] = &[
    "address-level1",
    "address-level2",
    "address-level3",
    "address-level4",
    "address-line1",
    "address-line2",
    "address-line3",
    "country",
    "country-name",
    "postal-code",
    "street-address",
];

const SECTION_PREFIX: &str = "section-";

/// Whether the tokens of an `autocomplete` value are valid.
#[must_use]
pub fn valid_tokens(tokens: &[&str]) -> bool {
    match tokens {
        [] => true,
        [token] => single_valid(token),
        [first, second, ..] => multi_valid(first, second, tokens),
    }
}

fn single_valid(token: &str) -> bool {
    token.is_empty() || token.starts_with(SECTION_PREFIX) || VALID_VALUES.contains(&token)
}

fn multi_valid(first: &str, second: &str, tokens: &[&str]) -> bool {
    first.starts_with(SECTION_PREFIX)
        || matches!(first, "billing" | "shipping")
            && (BILLING_AND_SHIPPING_ADDRESS.contains(&second) || VALID_VALUES.contains(&second))
        || tokens.iter().all(|token| VALID_VALUES.contains(token))
}
