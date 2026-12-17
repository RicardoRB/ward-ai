@Deprecated("use New")
class Replaced

@FunctionalInterface
annotation class FunctionalInterface

class Holder {
    val note = "@java.lang.Deprecated"

    // @java.lang.Override is what a Java class writes here
    override fun toString() = note
}
