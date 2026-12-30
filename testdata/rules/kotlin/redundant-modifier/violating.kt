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
