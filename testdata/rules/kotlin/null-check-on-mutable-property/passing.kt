class Holder(private val count: Int?) {
    var label: String? = null

    fun show() {
        if (count != null) {
            println(2 + count!!)
        }
    }

    fun name() {
        val copy = label
        if (copy != null) {
            println(copy.length)
        }
    }

    fun shadowed(label: String?) {
        if (label != null) {
            println(label!!.length)
        }
    }

    fun smart() {
        if (label != null) {
            println("set")
        }
    }
}
