package fixture

class Cache(private val used: Int, other: Int) {
    private val limit = 10
    private val shown = 1
    @Inject private val injected = 2
    /** Visible. */
    val visible = 3
    private val serialVersionUID = 1L

    fun size() = used + limit + other

    fun show() = "value $shown"
}

/** The text. */
val text = "private val unused = 1"
// private val unused = 1

private const val PREFIX = "--x-"
private const val GREETING = "hello"
private val tail = "!"
private val raw = "raw"

fun key(name: String) = "$PREFIX$name"

fun greet(name: String) = "$GREETING $name$tail" + """$raw$name"""
