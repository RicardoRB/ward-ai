@testable import Shop
import XCTest

final class ShopTests: XCTestCase {
    private let book = "Book"

    func testAddsAnItem() {
        var cart = Cart()
        cart.add(book)
        XCTAssertEqual(cart.items, [book])
    }

    func testServiceSavesTheAddedItem() {
        let repository: CartRepository = InMemoryCartRepository()
        CartService(cartRepository: repository).addItem(book)
        XCTAssertEqual(repository.load().items, [book])
    }

    func testRepositoryReplacesTheStoredCart() {
        let repository: CartRepository = InMemoryCartRepository()
        var cart = Cart()
        cart.add(book)
        repository.save(cart)
        XCTAssertEqual(repository.load().items, [book])
    }
}
