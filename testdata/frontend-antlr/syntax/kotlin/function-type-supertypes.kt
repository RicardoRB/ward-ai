package example

class Counter : () -> Int {
    override fun invoke(): Int = 1
}

class Mapper : (String) -> Int, Comparable<Mapper> {
    override fun invoke(value: String): Int = value.length
    override fun compareTo(other: Mapper): Int = 0
}

class Receiver : String.(Int) -> Boolean {
    override fun invoke(receiver: String, value: Int): Boolean = receiver.length > value
}

class Suspending : suspend (Int) -> Unit {
    override suspend fun invoke(value: Int) {}
}

interface Provider : () -> String

object Singleton : () -> Unit {
    override fun invoke() {}
}
