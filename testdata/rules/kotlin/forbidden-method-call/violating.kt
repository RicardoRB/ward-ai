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
