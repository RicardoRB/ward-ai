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

async fn config(value: u32) -> u32 {
    value
}

async fn load() -> u32 {
    1
}

async fn caller(flag: &AtomicU32, holder: Holder) {
    let config = config(1).await;
    see(config);
    see(holder.config);
    flag.load(Ordering::SeqCst);
    load().await;
}
