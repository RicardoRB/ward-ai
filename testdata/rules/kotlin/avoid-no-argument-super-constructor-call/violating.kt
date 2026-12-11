package fixture

open class Base(val v: Int = 0)
class A : Base {
    constructor() : super()
}
class B : Base {
    constructor(x: Int) : super() {
        println(x)
    }
}
