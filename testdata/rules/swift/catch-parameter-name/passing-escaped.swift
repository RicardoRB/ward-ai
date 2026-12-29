func close() {
    do {
        try run()
    } catch let `default` {
        print(`default`)
    }
}
