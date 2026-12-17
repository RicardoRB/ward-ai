package fixture

class HttpClient

fun parseXmlBody() {}

fun getXMLDoc() {}

const val MAX_URL = 1
val URL_BASE = ""

open class Reader {
    open fun parseXml() {}
}

class Impl : Reader() {
    override fun parseXml() {}
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab

external interface Stats {
    fun isHTTPSSocket(): Boolean
}

internal external open class Dirent {
    open fun isFIFO(): Boolean
}
