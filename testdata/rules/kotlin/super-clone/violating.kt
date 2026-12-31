package fixture

open class A : Cloneable {
    override fun clone(): Any {
        return A()
    }
}

open class B : Cloneable {
    public override fun clone(): B = B()
}

open class Other : Base() {
    override fun clone(): Any = helper<Base>.clone()
}

open class Field : Base() {
    override fun clone(): Any = copy.clone()
}
