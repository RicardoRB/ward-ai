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
