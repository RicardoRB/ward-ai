package fixture

class Box<T>(val value: T)

class Cache<K, V>

class Keyed<TKey>

class Holder {
    fun <R> map(value: R): R = value
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
