package fixture

public class A {
    public fun f() {}
    public val x = 1
}
public fun top() {}
fun implicit() {}

class Own : Base() {
    override fun f() {
        val local = 1
    }

    public fun g() {}
}

interface Shape {
    fun area(): Int
}

open class Plain {
    open fun f() {}
}

class Square : Shape {
    public override fun area() = 1
}

class Sub : Plain() {
    public override fun f() {}
}

class Named : Unseen() {
    public override fun toString() = "named"
}

class Outside : java.io.Closeable {
    public override fun close() {}
}
