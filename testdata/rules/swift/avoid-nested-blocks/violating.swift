func prepare() {
    do {
        let scratch = 1
        print(scratch)
    }
}
func labelled(x: Int) {
    unused: do {
        work()
    }
    outer: do {
        inner: do {
            break outer
        }
    }
}
