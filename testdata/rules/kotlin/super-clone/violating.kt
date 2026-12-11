package fixture

class A : Cloneable {
    override fun clone(): Any {
        return A()
    }
}

class B : Cloneable {
    public override fun clone(): B = B()
}
