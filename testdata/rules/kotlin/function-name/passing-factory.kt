package fixture

class Widget(val size: Int)

fun Widget(): Widget = Widget(0)

fun Widget(size: String): Widget = Widget(size.length)

private fun Widget(size: Int, wide: Boolean = true) = Widget(size).also { println(wide) }

class Reader(val text: String, val mode: Int)

fun Reader(json: Boolean, text: String) =
    if (json) Reader(text, 1)
    else Reader(text, 2)

@Composable
fun Screen() {
    println("drawn")
}

interface Source

class SourceOfLines(val lines: List<String>) : Source

class SourceOfText(val text: String) : Source

fun Source(lines: Boolean, text: String): Source = when (lines) {
    true -> SourceOfLines(listOf(text))
    false -> SourceOfText(text)
}
