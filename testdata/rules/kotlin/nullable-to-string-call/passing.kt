// A safe call, a guarded value, a non-null value and a template are not reported.
class Printer {
    fun safe(value: Any?): String {
        return value?.toString() ?: "-"
    }

    fun plain(value: Any): String {
        return value.toString() + "${value}"
    }

    fun guarded(value: Any?): String {
        if (value == null) return "-"
        return value.toString()
    }

    fun template(value: Any?): String {
        return "value: ${value}"
    }
}
