package fixture

class Box<T>(val value: T)

class Cache<K, V>

class Keyed<TKey>

class Holder {
    fun <r> map(value: r): r = value
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
