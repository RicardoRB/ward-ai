pub async fn load() -> u32 {
    42
}

pub struct Client;

impl Client {
    pub async fn ping(&self) -> bool {
        true
    }
}
