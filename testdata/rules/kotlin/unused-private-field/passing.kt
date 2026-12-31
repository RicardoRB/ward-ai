package fixture
import javax.persistence.Entity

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

private data class Point(private val x: Int, private val y: Int)

@JvmInline
value class Token(private val raw: String)

class Payloads {
    @Serializable
    private data class Reply(
        private val message: String?,
        private val detail: String = "none",
    )

    @Serializable
    @SerialName("record")
    class Record(
        private val label: String,
    ) {
        private val version = 1
    }
}

@Entity
class Account(private val id: Long) {
    private var owner: String = ""
}

@javax.persistence.Embeddable
class Address {
    private var street: String = ""
}
