struct Item {
    var cost: Double?
}

func price(isNil: Bool, x: Item?, y: Double?) -> Double {
    return isNil ?
        x?.cost ?? 0.0 :
        y ?? 0.0
}

func label(flag: Bool, name: String?) -> String {
    flag
        ? name ?? "none"
        : "off"
}
