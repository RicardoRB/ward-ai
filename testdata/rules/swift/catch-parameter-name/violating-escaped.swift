func closeBad() {
    do {
        try run()
    } catch let `Default` {
        print(`Default`)
    }
}
