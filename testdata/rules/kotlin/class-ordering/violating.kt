package fixture

class Account(val id: Int) {
    fun open() {}

    val balance = 0

    constructor(name: String) : this(1)

    companion object {
        const val LIMIT = 1
    }

    init {
        check(true)
    }
}
