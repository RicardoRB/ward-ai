package fixture

class A {
    protected fun finalize() {
        println("done")
        super.finalize()
    }

    fun finalize(flag: Boolean) {}

    // protected fun finalize() {}
    val text = "protected fun finalize() {}"
}
