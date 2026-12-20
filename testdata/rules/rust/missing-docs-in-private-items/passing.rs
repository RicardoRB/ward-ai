/// Gives one.
fn helper() -> u32 {
    1
}

/// Holds a value.
struct Hidden {
    value: u32,
}

pub fn public() -> u32 {
    helper() + Hidden { value: 1 }.value
}

#[test]
fn checks() {}

fn main() {
    let text = "fn helper() {}";
    // fn undocumented() {}
    let _ = text;
}

#[cfg(test)]
mod tests {
    struct Fixture {
        value: u32,
    }

    fn helper() -> u32 {
        Fixture { value: 1 }.value
    }

    #[tokio::test]
    async fn runs() {
        let _ = helper();
    }
}
