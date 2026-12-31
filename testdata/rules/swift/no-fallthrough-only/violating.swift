switch value {
case 1: fallthrough
case 2: print("two")
default: break
}
switch mode {
case .a: fallthrough
case .b: break
@unknown default: break
}
switch mode {
case .a: fallthrough
default: break
}
