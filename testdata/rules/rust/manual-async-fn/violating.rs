use std::future::Future;

fn fetch(id: u32) -> impl Future<Output = u32> {
    async move { id + 1 }
}

struct Client;

impl Client {
    fn ping(&self) -> impl Future<Output = ()> {
        async {}
    }
}
