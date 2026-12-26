package fixture

fun check(flag: Boolean, other: Boolean) {
    if (flag) run()
    if (flag && other) run()
    if (!flag) run()
    if (flag == other) run()
    while (true) run()
}

class Holder(val ready: Boolean, val next: Holder?)

fun nullable(holder: Holder?, text: String?) {
    if (holder?.ready == true) run()
    if (holder?.next?.ready != false) run()
    if (text?.startsWith("a") == true) run()
    if (text?.let { it.isEmpty() || it.length > 3 } != false) run()
    if ((holder as? Holder)?.ready == true) run()
}

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab

class Theme(val dark: Boolean?, var lit: Boolean?) {
    fun known(): Boolean? = dark

    fun check(map: Map<String, Boolean>, list: List<String>, flag: Boolean?) {
        if (map["a"] == true) run()
        if (map.get("a") != false) run()
        if (list.firstOrNull()?.isBlank() != false) run()
        if (list.getOrNull(1) == true) run()
        if (flag == true) run()
        if (dark == false) run()
        if (this.lit == true) run()
        if (known() == true) run()
        val copy = map["b"]
        if (copy == true) run()
        if ((map["c"]) == true) run()
        if ((flag ?: null) == true) run()
    }
}
