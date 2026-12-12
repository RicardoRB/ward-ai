use rand::rngs::OsRng;

fn token() -> u64 {
    let mut rng = OsRng;
    rng.next_u64()
}

fn other() -> u32 {
    rand::random()
}

// SmallRng::seed_from_u64(7) and fastrand::u32(..) in a comment
const NOTE: &str = "SmallRng::seed_from_u64(7) and fastrand::u32(..)";
