package fixture

class AppError(var code: Int) : Exception()

class Failure : RuntimeException() {
    var detail = ""
}
