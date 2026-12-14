trait Source {
    async fn load(&self) -> u8;
}

struct Fixed;

impl Source for Fixed {
    async fn load(&self) -> u8 {
        7
    }
}
