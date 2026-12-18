/// The items the shopper has added to the cart.
public struct Cart {
    /// The item names, in the order they were added.
    public private(set) var items: [String] = []

    /// Creates an empty instance.
    public init() {
        items = []
    }

    /// Appends the item to the cart.
    ///
    /// - Parameter item: The item name.
    public mutating func add(_ item: String) {
        items.append(item)
    }
}
