const SMALL: [u8; 1024] = [0; 1024];
static TABLE: [u8; 1000000] = [0; 1000000];

fn text() -> &'static str {
    // const TABLE: [u8; 1000000] = [0; 1000000];
    "const TABLE: [u8; 1000000] = [0; 1000000];"
}
