package sample

typealias Solid<T> = T & Any

fun <T> solid(value: T & Any): T & Any = value

fun <T> (T & Any).twice(): List<T & Any> = listOf<T & Any>(this, this)

fun <T> pick(value: T, other: (T & Any)?, block: (T & Any) -> Unit): Any {
    val kept: T & Any = value as T & Any
    block(kept)
    return other ?: kept
}

class Ranked<T>(val first: T & @UnsafeVariance Any) : Comparable<T & Any> {
    override fun compareTo(other: T & Any): Int = 0
}
