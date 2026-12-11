package fixture

import kotlin.system.exitProcess

fun main(args: Array<String>) {
    if (args.isEmpty()) exitProcess(1)
    args.forEach { if (it.isEmpty()) exitProcess(2) }
}
fun other(): Int {
    // exitProcess(1)
    val text = "exitProcess(1) System.exit(2)"
    return text.length
}
