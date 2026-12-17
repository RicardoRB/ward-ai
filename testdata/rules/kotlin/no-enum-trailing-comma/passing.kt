package fixture

enum class Color { RED, GREEN, BLUE }
enum class Level {
    LOW,
    HIGH
}
enum class Mode { ON, OFF; fun flip(): Mode = if (this == ON) OFF else ON }
// enum class Commented { A, B, }
val text = "enum class Texted { A, B, }"
