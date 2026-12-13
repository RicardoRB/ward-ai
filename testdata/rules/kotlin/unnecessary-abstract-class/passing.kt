package fixture

abstract class Shape {
    abstract fun area(): Double
}
// abstract class Empty {
val ward1032_0 = "abstract class Empty {"
/*
package fixture

abstract class Empty {
    fun hello() = "hello"
}
*/
val ward1032Block = """
package fixture

abstract class Empty {
    fun hello() = "hello"
}
"""

@Serializable
abstract class Node {
    val id: Int = 0
}
