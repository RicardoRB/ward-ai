func load() -> AnyClass? {
    return NSClassFromString("App.Home")
}

func select() -> Selector {
    return NSSelectorFromString("refresh")
}

// NSClassFromString(name) in a comment
let note = "NSClassFromString(name)"
