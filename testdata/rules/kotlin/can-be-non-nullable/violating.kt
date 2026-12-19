class Parser {
    fun a(text: String?) {
        requireNotNull(text)
        println(text)
    }

    private fun b(count: Int?) {
        val n = count!!
    }

    fun c(name: String?) = name!!.length

    fun d(value: String?) {
        if (value == null) throw IllegalArgumentException()
    }

    fun e(first: String?, second: String?) {
        checkNotNull(first)
        second!!.length
    }
}
