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

async fn ready_value() -> u32 {
    1
}

async fn raced() -> u32 {
    2
}

async fn built() -> u32 {
    3
}

async fn built_on_demand() -> u32 {
    4
}

async fn spawned() {}

pub async fn drivers(cell: &OnceCell<u32>) {
    let held = ready_value();
    tokio::pin!(held);
    tokio::select! {
        _ = raced() => {}
    }
    block_on(built());
    cell.get_or_init(built_on_demand).await;
    tokio::spawn(spawned());
}

pub struct Jobs;

impl Jobs {
    async fn run(&self) -> u32 {
        5
    }

    async fn fetch() -> u32 {
        6
    }

    pub fn start(&self) -> Vec<Task> {
        vec![spawn(self.run()), spawn_with(Self::fetch)]
    }
}

#[maybe_tokio_test]
async fn rewritten_by_the_attribute() {
    check();
}
