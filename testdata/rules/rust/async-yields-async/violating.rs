fn nested() {
    let a = async { async { 1 } };
    let b = async move {
        let x = compute();
        async move { x + 1 }
    };
    let _ = (a, b);
}
