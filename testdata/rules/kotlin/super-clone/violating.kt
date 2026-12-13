package fixture

open class A : Cloneable {
    override fun clone(): Any {
        return A()
    }
}

open class B : Cloneable {
    public override fun clone(): B = B()
}
