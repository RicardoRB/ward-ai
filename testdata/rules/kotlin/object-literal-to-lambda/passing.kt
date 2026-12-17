package fixture

val task = Runnable { println("run") }

val self = object : Runnable {
    override fun run() {
        println(this)
    }
}
// val task = object : Runnable {
val ward1032_0 = "val task = object : Runnable {"
/*
package fixture

val task = object : Runnable {
    override fun run() {
        println("run")
    }
}
*/
val ward1032Block = """
package fixture

val task = object : Runnable {
    override fun run() {
        println("run")
    }
}
"""
