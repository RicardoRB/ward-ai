// Every requireNotNull here has a nullable argument, a message lambda or another callee.
class Checker {
    fun check(name: String?): String {
        return requireNotNull(name)
    }

    fun withMessage(name: String): String {
        return requireNotNull(name) { "missing" }
    }

    fun other(name: String): String {
        return require(name.isNotEmpty()).toString()
    }
}
