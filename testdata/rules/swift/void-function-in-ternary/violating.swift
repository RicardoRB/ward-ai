perform { elem in
    elem.isEmpty() ? .emptyValue() : .number(elem)
    return 1
}
subscript(index: Int) -> Int {
    index == 0 ? something() : somethingElse(index)
    return index
}
func run() {
    flag ? doA() : doB()
    done()
}
if on { mode ? lit() : dark() } else { off() }
var level: Int {
    set { mode ? lit() : dark() }
    get { 1 }
}
var count: Int {
    for row in rows { mode ? lit() : dark() }
    return 0
}
func apply() -> Lamp {
    if on {
        mode ? lit() : dark()
        done()
    }
    return off()
}
