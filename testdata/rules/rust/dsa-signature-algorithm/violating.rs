fn keys(components: Components) {
    let first = dsa::SigningKey::generate(&mut rng, components);
    let second = Dsa::generate(2048);
}

type Key = dsa::VerifyingKey;
