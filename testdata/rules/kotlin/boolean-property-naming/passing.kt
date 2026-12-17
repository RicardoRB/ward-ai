package fixture

val isEnabled: Boolean = true
val hasItems: Boolean = false
val areEqual: Boolean = true
val count: Int = 1
val maybe: Boolean? = null
class Settings(val isVisible: Boolean, flag: Boolean, override val shown: Boolean) {
    override val enabled: Boolean = false
}
fun f() {
    val flag: Boolean = true
}
// val enabled: Boolean = true
val text = "val enabled: Boolean = true"

actual class RealSource : Source {
    actual var closed: Boolean = false
}
