package fixture

val userName = "x"

const val MAX_RETRIES = 3

class Hasher {
    val digestSize = 16

    companion object {
        val EMPTY_KEY = ByteArray(0)
        private val DEFAULT_SEED = listOf(1, 2)
    }
}

object Limits {
    val MAX_SEGMENTS = listOf(8, 16)
}

private val MinWidth = 280.dp

private val SERVICES = hashSetOf("a", "b")

class Events {
    private val _events = Channel<Int>()
    val events get() = _events
}

class Impl : Api {
    override var item_id: Long = 0
}

internal val SERIALIZER_CACHE = createCache { 1 }

val DEFAULT_METHODS = listOf("get", "post")

fun discard() {
    val _ = compute()
}

actual val ApplicationDispatcher: Int = 0

external val Host_Value: Int
