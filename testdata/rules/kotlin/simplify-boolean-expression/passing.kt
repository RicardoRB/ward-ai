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
