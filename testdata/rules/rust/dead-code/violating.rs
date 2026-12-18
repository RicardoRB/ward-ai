fn helper() -> u8 {
    1
}

const LIMIT: u8 = 3;

struct Unused;

pub fn exported() -> u8 {
    2
}

pub(crate) fn crate_private() {}

mod docs_only {
    #![cfg_attr(docsrs, doc(hidden))]
    fn shown_only_in_docs() {}
}
