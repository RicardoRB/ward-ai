package fixture

import kotlin.system.exitProcess

fun stop() {
    exitProcess(1)
}
fun halt() {
    System.exit(2)
}
fun kill() {
    Runtime.getRuntime().halt(3)
}
