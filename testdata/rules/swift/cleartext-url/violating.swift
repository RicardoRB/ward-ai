import Foundation

func endpoints() {
    let api = URL(string: "http://api.shop-service.io/v1/items")
    let login = URL(string: "http://shop-service.io/login?next=/home")
    _ = (api, login)
}
