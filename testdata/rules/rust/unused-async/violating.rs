pub async fn load() -> u32 {
    42
}

pub struct Client;

impl Client {
    pub async fn ping(&self) -> bool {
        true
    }
}

async fn respond(code: u16) -> u16 {
    code
}

pub struct Peers;

impl Peers {
    async fn broadcast(&self) -> usize {
        1
    }
}

#[cfg(unix)]
pub async fn serve(peers: &Peers) {
    let status = respond(200).await;
    peers.broadcast().await;
    log(status);
}

#[inline]
async fn unused_elsewhere() {}
