var price: Double {
    return hasDiscount ? calculatePriceWithDiscount() : calculateRegularPrice()
}
chevronView.image = collapsed ? .icon(.mediumChevronDown) : .icon(.mediumChevronUp)
array.map { elem in
    elem.isEmpty() ? .emptyValue() : .number(elem)
}
func compute(data: [Int]) -> Int {
    data.isEmpty ? 0 : expensiveComputation(data)
}
var a = b ? c() : d()
var lamp: Lamp {
    mode ? lit() : dark()
}
struct Panel {
    static var lamp: Lamp { mode ? lit() : dark() }
    subscript(row: Int) -> Lamp {
        row == 0 ? lit() : dark()
    }
    var glow: Lamp {
        get { mode ? lit() : dark() }
    }
    var shade: Lamp {
        if on { mode ? lit() : dark() } else { off() }
    }
}
mask &<<= wide ? one() : two()
mask >>= wide ? one() : two()
total -= wide ? one() : two()
total *= wide ? one() : two()
let shade = if on { mode ? lit() : dark() } else { off() }
chosen = switch kind {
case .warm: mode ? lit() : dark()
default: off()
}
func tone() -> Lamp {
    if on { mode ? lit() : dark() } else { off() }
}
func hue() -> Lamp {
    switch kind {
    case .warm: mode ? lit() : dark()
    default: off()
    }
}
send(mode ? lit() : dark())
