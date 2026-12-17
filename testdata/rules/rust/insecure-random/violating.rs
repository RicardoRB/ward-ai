use rand::rngs::SmallRng;
use rand::SeedableRng;

fn token() -> u64 {
    let mut rng = SmallRng::seed_from_u64(7);
    rng.next_u64()
}

fn code() -> u32 {
    fastrand::u32(..)
}
