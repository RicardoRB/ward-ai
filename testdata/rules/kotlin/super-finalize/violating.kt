package fixture

class A {
    protected fun finalize() {
        println("done")
    }
}

class Other : Base() {
    fun finalize() = release<Base>()
}
