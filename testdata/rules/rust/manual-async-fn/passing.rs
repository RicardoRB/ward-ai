use std::future::Future;

async fn fetch(id: u32) -> u32 {
    id + 1
}

fn lazy(id: u32) -> impl Future<Output = u32> {
    let doubled = id * 2;
    async move { doubled }
}

fn ready(id: u32) -> impl Future<Output = u32> {
    std::future::ready(id)
}

fn text() -> &'static str {
    // fn fetch(id: u32) -> impl Future<Output = u32> { async move { id } }
    "fn fetch(id: u32) -> impl Future<Output = u32> { async move { id } }"
}
