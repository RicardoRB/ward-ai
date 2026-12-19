interface Source {
    fun read(name: String?) {
        requireNotNull(name)
    }
}

open class Base {
    open fun a(text: String?) {
        requireNotNull(text)
    }

    fun b(text: String?) {
        if (text == null) return
        requireNotNull(text)
    }

    fun c(text: String?) {
        println("start")
        requireNotNull(text)
    }

    fun d(text: String? = null) {
        requireNotNull(text)
    }

    fun e(text: String?) {
        if (text != null) {
            text!!.length
        }
    }

    fun f(text: String?) = text?.length

    fun g(text: String) {
        requireNotNull(text)
    }

    fun h(text: String?, other: String) {
        requireNotNull(other)
        println(text)
    }

    // fun i(text: String?) { requireNotNull(text) }
    val note = "fun j(text: String?) = text!!.length"
}

class Child : Base() {
    override fun a(text: String?) {
        requireNotNull(text)
    }
}
