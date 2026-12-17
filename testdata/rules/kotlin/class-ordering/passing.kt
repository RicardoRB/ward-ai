package fixture

class Account(val id: Int) {
    val balance = 0

    init {
        check(true)
    }

    constructor(name: String) : this(1)

    fun open() {}

    class Nested

    companion object {
        const val LIMIT = 1
    }
}

val text = "class A { fun a() {} val b = 1 }"
// class A { fun a() {} val b = 1 }
