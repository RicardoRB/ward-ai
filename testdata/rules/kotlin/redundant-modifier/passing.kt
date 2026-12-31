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

class Widened : Base() {
    public override val x = 2
    public override fun f() {}
}

class Holder(public override val id: Int) : Base()

open class Guarded {
    protected open fun f() {}
    internal open val id = 1
}

class Opened : Guarded() {
    public override fun f() {}
    public override val id = 2
}

open class Middle : Guarded() {
    override fun f() {}
}

class Lower : Middle() {
    public override fun f() {}
}
