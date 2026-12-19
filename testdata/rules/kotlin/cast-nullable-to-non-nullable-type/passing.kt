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
