class Clock {
    @Deprecated("use the java.time classes")
    fun legacy(date: java.util.Date): Int {
        return date.getYear()
    }

    @Suppress("DEPRECATION")
    fun compat(date: java.util.Date): Int {
        return date.getYear()
    }

    fun ok(date: java.util.Date): Int {
        return date.hashCode()
    }

    // date.getYear()
    val note = "date.getYear()"
}
