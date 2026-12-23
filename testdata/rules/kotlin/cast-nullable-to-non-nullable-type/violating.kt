class Reader {
    fun read(raw: Any?): String {
        return raw as String
    }
}

class Point(val x: Int) {
    fun otherName(other: Any?, third: Any?): Boolean {
        if (javaClass != third?.javaClass) return false
        return (other as Point).x == x
    }

    fun staying(other: Any?): Boolean {
        if (javaClass != other?.javaClass) println("differs")
        return (other as Point).x == x
    }

    fun tooEarly(other: Any?): Boolean {
        val point = other as Point
        if (javaClass != other?.javaClass) return false
        return point.x == x
    }

    fun twoOthers(other: Any?, third: Any?): Boolean {
        if (other?.javaClass != third?.javaClass) return false
        return (other as Point).x == x
    }

    fun bothNeeded(other: Any?): Boolean {
        if (javaClass != other?.javaClass && x > 0) return false
        return (other as Point).x == x
    }
}
