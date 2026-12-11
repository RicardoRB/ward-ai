func run() {}
func check(flag: Bool) {
    if flag {
        print(1)
    }
    do { try run() } catch {}
    let text = "if flag {}"
    // if flag {}
}
