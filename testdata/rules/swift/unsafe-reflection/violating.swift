func load(_ name: String) -> AnyClass? {
    return NSClassFromString(name)
}

func select(_ name: String) -> Selector {
    return NSSelectorFromString(name + "Action")
}
