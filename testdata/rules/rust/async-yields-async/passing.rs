fn nested() {
    let awaited = async { async { 1 }.await };
    let sequence = async {
        async { 1 }.await;
        2
    };
    let statement = async {
        async { 1 };
    };
    let closure = || async { 1 };
    let plain = async { 3 };
    let _ = (awaited, sequence, statement, closure, plain);
}

// async { async { 1 } } in a comment
const NOTE: &str = "async { async { 1 } }";
