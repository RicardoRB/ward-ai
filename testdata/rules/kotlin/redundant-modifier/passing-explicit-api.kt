package fixture

@Suppress("unused")
public class A {
    public fun f() {}
    public val x = 1
}

public object Registry

public typealias Names = List<String>

internal fun helper() {}

private val hidden = 1

public const val NAME = "a"

actual class Platform
