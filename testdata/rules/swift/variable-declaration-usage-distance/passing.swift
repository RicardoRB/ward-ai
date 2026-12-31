func load() {
    var total = 0
    let a = 1
    print(total)
}
func store() {
    var response = 0
    let a = 1
    let b = 2
    let c = 3
    run { response = a + b + c }
    print(response)
}
func commented() {
    var words = 0
    // a comment is not a statement
    // and neither is this one
    // nor this one
    let a = 1
    print(a, words)
}
func gather() {
    var v1 = 0
    var v2 = 0
    var v3 = 0
    var v4 = 0
    var v5 = 0
    mutate(&v1, &v2, &v3, &v4, &v5)
}
func time() {
    var start = CFAbsoluteTimeGetCurrent()
    step()
    step()
    step()
    step()
    print(start)
    var began = Date()
    step()
    step()
    step()
    step()
    print(began)
}
func snapshot() {
    let before = count()
    step()
    step()
    step()
    step()
    print(before)
}

func timed() {
    let started = CACurrentMediaTime()
    a()
    b()
    c()
    d()
    report(started)
}
