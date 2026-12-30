func f(x: E) {
    switch x {
    case let .foo(a, b): break
    default: break
    }
}
// case .foo(let a, let b): break
let ward1032_0 = "case .foo(let a, let b): break"
switch pair {
case .five(let i, var j): break
case .six(var i, let j): break
case .seven(let i, let j, var k): break
case .eight(let i, 1): break
case .nine(let i): break
default: break
}
switch nested {
case .outer(let a, .inner(var b)): break
case .first(let a), .second(var a): break
default: break
}
