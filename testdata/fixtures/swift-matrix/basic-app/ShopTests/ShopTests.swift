import ShopKit
import Testing

@Suite final class ShopTests {
    private let book = "Book"

    @Test func addsAnItem() {
        var cart = Cart()
        cart.add(book)
        #expect(cart.items == [book])
    }

    @Test func serviceSavesTheAddedItem() {
        let repository: CartRepository = InMemoryCartRepository()
        CartService(cartRepository: repository).addItem(book)
        #expect(repository.load().items == [book])
    }

    @Test func repositoryReplacesTheStoredCart() {
        let repository: CartRepository = InMemoryCartRepository()
        var cart = Cart()
        cart.add(book)
        repository.save(cart)
        #expect(repository.load().items == [book])
    }
}
