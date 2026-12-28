package fixture

class Widget(val size: Int)

fun Gadget(): Widget = Widget(0)

interface Codec

fun JsonCodec(): Codec = JsonText

fun Parser(text: String) = IllegalStateException(text)

private fun Json(mode: Int) {
    val built = Json {
        println(mode)
    }
}
