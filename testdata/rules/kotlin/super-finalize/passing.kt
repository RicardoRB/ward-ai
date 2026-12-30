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

class Qualified : Base() {
    fun finalize() {
        super<Base>.finalize()
    }
}

class Native {
    external fun finalize()
}

abstract class Deferred {
    abstract fun finalize()
}

interface Contract {
    fun finalize()
}
