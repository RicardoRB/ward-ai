package example

context(logger: Logger, clock: Clock)
fun stamp(message: String): String = "${clock.now()} $message"

context(Logger)
fun plain() {
    println("plain")
}

context(Logger, Clock)
val Int.doubled: Int
    get() = this * 2

val handler: context(Logger, Clock) String.() -> Int = { length }

fun run(block: context(Logger) () -> Unit) {
    block(NoopLogger)
}

fun nested(action: (context(Logger) String.(Int) -> Boolean)?) {
    println(action)
}

class Holder {
    context(logger: Logger)
    fun member(): Int = 1
}
