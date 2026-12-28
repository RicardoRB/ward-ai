import fixture.lib.Alpha
import fixture.lib.Bravo
import fixture.lib.Charlie
import fixture.lib.Delta
import fixture.lib.Echo
import fixture.lib.Foxtrot
import fixture.lib.Golf
import fixture.lib.Hotel

class Factory {
    fun make1() = Type01()
    fun make2() = Type02()
    fun make3() = Type03()
    fun make4() = Type04()
    fun make5() = Type05()
    fun make6() = Type06()
    fun make7() = Type07()

    private val note = "Extra01() Extra02() Extra03()"

    // Extra01() Extra02() Extra03() are written in the text only
    fun lower() = listOf(1).map(::println)
}

class Type01
class Type02
class Type03
class Type04
class Type05
class Type06
class Type07

/** Capitalized functions of a library or of the file construct nothing that is known. */
class Screen {
    fun draw() {
        Alpha()
        Bravo()
        Charlie()
        Delta()
        Echo()
        Foxtrot()
        Golf()
        Hotel()
    }

    fun build() {
        Source()
        Sink()
        Shape()
        Kind()
        Registry()
        Panel()
        Missing01()
        Missing02()
    }
}

interface Source
interface Sink
sealed class Shape
abstract class Kind
object Registry

fun Source(): Source = TODO()
fun Sink(): Sink = TODO()
fun Shape(): Shape = TODO()
fun Kind(): Kind = TODO()
fun Panel() = Unit
