/// Loads and saves the shopper's cart.
public protocol CartRepository {
    /// Returns the stored cart.
    ///
    /// - Returns: The cart.
    func load() -> Cart

    /// Stores the cart.
    ///
    /// - Parameter cart: The cart to store.
    func save(_ cart: Cart)
}
