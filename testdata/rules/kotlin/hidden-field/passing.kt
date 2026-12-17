class Account {
    private val balance = 0

    fun deposit(amount: Int) {
        println(amount + balance)
    }

    fun reset() {
        val count = 0
        println(count)
    }
}

class Paths {
    val Any.packagePath: String get() = "x"

    fun resolve() {
        val packagePath = "y"
        println(packagePath)
    }
}
