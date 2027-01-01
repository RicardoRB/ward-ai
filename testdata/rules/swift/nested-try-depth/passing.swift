func load() {
    do {
        do {
            try read()
        } catch {}
    } catch {}
    // do { do { do { } catch {} } catch {} } catch {}
    let text = "do { do { do { } } }"
}
func scoped() {
    do {
        do {
            do {
                let x = 1
            }
        }
    }
}
