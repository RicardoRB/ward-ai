open class Base {
    open fun log(message: String) {}
}

class Logger : Base() {
    fun write(message: String) {}

    fun explicit(message: String): Unit = write(message)

    fun block(message: String) {
        write(message)
    }

    fun size(message: String) = message.length

    fun text(message: String) = message.trim()

    fun copy() = Logger()

    override fun log(message: String) = write(message)

    // fun trace(message: String) = write(message)
    val note = "fun trace(message: String) = write(message)"
}
