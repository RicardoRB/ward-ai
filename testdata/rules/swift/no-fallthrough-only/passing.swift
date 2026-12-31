switch value {
case 1: print("one"); fallthrough
case 2: print("two")
default: break
}
// case 1: fallthrough
let ward1032_0 = "case 1: fallthrough"
switch mode {
case .a: fallthrough
@unknown default: break
}
switch mode {
case .a: fallthrough
@unknown case _: break
}
