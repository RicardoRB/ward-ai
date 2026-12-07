package shop.api

import java.time.Instant
import java.util.UUID as Id
import java.util.concurrent.*

class Order<out T : Comparable<T>, K>(
    val id: Id,
    internal var notes: List<String>?,
    vararg val tags: String,
) where K : CharSequence, K : Comparable<K> {
    protected open val created: Instant? = null
    val counts: Array<Int> = arrayOf()
    val flags: IntArray? = null
    var handler: ((T) -> Unit)? = null
    val nested: Map<String, List<T?>> = emptyMap()
    val pool: Executor? = null

    fun <R> map(transform: (T) -> R, fallback: R? = null): List<R> = emptyList()

    internal fun weight(scale: Double?, count: Int = 1): Long = 0L

    private fun secret(): Unit {}

    fun Byte.extended(other: Short?): Char = 'a'

    inner class Line(val amount: Float)
}

sealed interface Event<in E> {
    fun accept(event: E): Boolean
}

abstract class Base protected constructor(val name: String) {
    constructor() : this("")
    abstract fun describe(): String
    open fun hook() {}
}
