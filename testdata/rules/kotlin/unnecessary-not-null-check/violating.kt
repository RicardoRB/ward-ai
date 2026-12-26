class Checker {
    fun check(name: String): String {
        return requireNotNull(name)
    }

    fun state(name: String): String {
        return checkNotNull(name)
    }
}
