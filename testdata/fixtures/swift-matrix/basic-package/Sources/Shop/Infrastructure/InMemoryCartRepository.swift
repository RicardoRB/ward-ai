/// Keeps the cart in memory, for tests and previews.
public final class InMemoryCartRepository: CartRepository {
    private var cart: Cart

    /// Creates an empty instance.
    public init() {
        cart = Cart()
    }

    /// Returns the cart held in memory.
    ///
    /// - Returns: The cart.
    public func load() -> Cart {
        cart
    }

    /// Replaces the cart held in memory.
    ///
    /// - Parameter updated: The new cart.
    public func save(_ updated: Cart) {
        cart = updated
    }
}
