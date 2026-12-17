package fixture

open class Base(val v: Int = 0)
class A : Base {
    constructor(x: Int) : super(x)
    constructor() : this(1)
}
class B : Base()
// class C : Base { constructor() : super() }
val text = "constructor() : super()"
