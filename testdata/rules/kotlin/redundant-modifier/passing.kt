package fixture

class A {
    fun f() {}
    internal val x = 1
    private val y = 2
    protected open fun g() {}
}
// public fun top() {}
val text = "public fun top() {}"
val publicKey = "key"
