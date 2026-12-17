pub async fn load() -> u32 {
    other().await
}

pub async fn other() -> u32 {
    futures::future::ready(1).await
}

pub struct Client;

pub trait Service {
    async fn call(&self) -> u8;
}

impl Service for Client {
    async fn call(&self) -> u8 {
        1
    }
}

pub fn text() -> &'static str {
    // async fn f() -> u32 { 1 }
    "async fn f() -> u32 { 1 }"
}

#[runtime::test]
async fn attribute_makes_it_a_test() {
    check();
}
