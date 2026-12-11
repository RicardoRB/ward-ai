package fixture

private final fun hidden() {}

class Holder {
    private lateinit var name: String

    public override fun toString(): String = name
}

public data class Pair(val a: Int)

internal inline fun <reified T> kind() = T::class

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
