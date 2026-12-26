class Printer {
    fun call(value: Any?): String {
        return value.toString()
    }

    fun chained(value: Any?): String {
        return value.toString().trim()
    }
}
