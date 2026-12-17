trait Source {
    async fn load(&self) -> u8;
}

struct Fixed;

impl Source for Fixed {
    async fn load(&self) -> u8 {
        other().await
    }
}

struct Boxed;

#[async_trait]
impl Source for Boxed {
    async fn load(&self) -> u8 {
        7
    }
}

impl Fixed {
    async fn inherent(&self) -> u8 {
        7
    }
}
