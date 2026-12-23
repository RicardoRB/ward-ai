class Reader {
    fun safe(raw: Any?): String? {
        return raw as? String
    }

    fun nullable(raw: Any?): String? {
        return raw as String?
    }

    fun plain(raw: Any): String {
        return raw as String
    }

    fun guarded(raw: Any?): String {
        if (raw == null) return ""
        return raw as String
    }
}

class Point(val x: Int) {
    fun early(other: Any?): Boolean {
        if (javaClass != other?.javaClass) return false
        other as Point
        return x == other.x
    }

    fun mirrored(other: Any?): Boolean {
        if (this === other || other?.javaClass != this.javaClass) {
            return false
        }
        return (other as Point).x == x
    }

    fun thrown(other: Any?): Int {
        if (other?.javaClass != javaClass) throw IllegalArgumentException()
        return (other as Point).x
    }

    fun inside(other: Any?): Boolean {
        if (javaClass == other?.javaClass) {
            val point = other as Point
            return point.x == x
        }
        return false
    }

    fun chained(other: Any?): Boolean {
        return javaClass == other?.javaClass && (other as Point).x == x
    }
}
