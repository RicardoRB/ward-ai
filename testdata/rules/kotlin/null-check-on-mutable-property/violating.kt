class Holder(private var count: Int?) {
    var label: String? = null

    fun show() {
        if (count != null) {
            println(2 + count!!)
        }
    }

    fun name() {
        if (label != null) {
            println(label!!.length)
        }
    }
}
