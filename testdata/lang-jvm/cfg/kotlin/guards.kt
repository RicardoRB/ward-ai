val ALLOWED = setOf("a", "b")
val NAMES = listOf("x", "y")

fun notContains(key: String): String {
    if (!ALLOWED.contains(key)) {
        throw IllegalArgumentException(key)
    }
    return key
}

fun notIn(key: String): String {
    if ((key !in NAMES)) return ""
    return key
}

fun negatedIn(key: String, other: String): String {
    if (!(key in ALLOWED)) {
        println(other)
        return other
    }
    return key
}

fun parenthesesThatDoNotWrapAll(key: String): String {
    if ((key !in NAMES) && (key != "")) {
        return ""
    }
    return key
}

fun thenDoesNotLeave(key: String): String {
    if (key !in ALLOWED) {
        println(key)
    }
    return key
}

fun emptyThen(key: String): String {
    if (key !in ALLOWED) {
    }
    return key
}

fun notAnAllowList(key: String, local: Set<String>): String {
    if (key !in local) return ""
    return key
}

fun labelled(keys: List<String>): List<String> = keys.map { key ->
    if (key !in ALLOWED) return@map ""
    key
}

fun required(key: String, name: String): String {
    require(ALLOWED.contains(key))
    check(name in NAMES) { "unknown $name" }
    require(key in ALLOWED, { "bad" })
    require(key.isNotEmpty())
    return key + name
}
