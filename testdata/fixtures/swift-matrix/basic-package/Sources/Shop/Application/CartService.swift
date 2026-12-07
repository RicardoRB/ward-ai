/// Adds items to the shopper's cart through a repository.
public struct CartService {
    private let repository: CartRepository

    /// Creates a service that works on the given repository.
    public init(cartRepository: CartRepository) {
        self.repository = cartRepository
    }

    /// Adds the item to the stored cart.
    ///
    /// - Parameter item: The item name.
    public func addItem(_ item: String) {
        var cart = repository.load()
        cart.add(item)
        repository.save(cart)
    }
}
