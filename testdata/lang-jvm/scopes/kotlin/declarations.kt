package shop

import java.util.List as Items
import java.time.Instant

typealias Prices = Map<String, Int>

class Cart(val owner: String, var size: Int, start: Int) : Base() {
    val first = start + size

    companion object Factory {
        fun empty(): Cart = Cart("", 0, 0)
    }

    fun stamp(): Instant = Instant.now()
}

open class Base

enum class Color(val code: Int) {
    RED(1),
    GREEN(2) {
        override fun toString() = "green"
    };

    fun twice() = code * 2
}

interface Named {
    val name: String
}

fun Cart.describe(prices: Prices, items: Items<String>): String {
    val total = prices.values.sum()
    return owner + total + items.size
}
