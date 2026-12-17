package fixture

open class A : Cloneable {
    override fun clone(): Any {
        return super.clone()
    }
}

open class B : Cloneable {
    override fun clone(): B = super.clone() as B

    fun clone(depth: Int): B = B()

    // fun clone(): B = B()
    val text = "override fun clone(): B = B()"
}

class Buffer : Cloneable {
    public override fun clone(): Buffer = copy()
}
