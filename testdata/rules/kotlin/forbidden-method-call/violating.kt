fun log(message: String) {
    println(message)
    print("done")
}

class Plain {
    fun show() = println("shown")
}

open class Base

class Child : Base() {
    fun show() = println("inherited scope")
}

class Printer {
    fun println(value: String) {}
}

fun announce() {
    println("a member of another class is not visible here")
}

class Worker : Thread() {
    override fun run() {
        println("working")
    }
}

fun String.shout() {
    println(this)
}

fun describe(count: Int) {
    with(count) { println("count is $this") }
}

fun java.net.URI.where() {
    println("an extension on a class that has no println")
}
