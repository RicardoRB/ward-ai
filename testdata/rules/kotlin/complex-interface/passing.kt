package fixture

interface Narrow {
    fun m1()
    fun m2()
    fun m3()
    fun m4()
    fun m5()
    fun m6()
    fun m7()
    val p1: Int
    val p2: Int
    val p3: Int
}

class Wide2 {
    fun m1() {}
    fun m2() {}
    fun m3() {}
    fun m4() {}
    fun m5() {}
    fun m6() {}
    fun m7() {}
    fun m8() {}
    fun m9() {}
    fun m10() {}
    fun m11() {}
    fun m12() {}
}

val text = "interface A { fun a() }"
// interface A { fun a() }

external interface Dirent {
    fun a(): Int
    fun b(): Int
    fun c(): Int
    fun d(): Int
    fun e(): Int
    fun f(): Int
    fun g(): Int
    fun h(): Int
    fun i(): Int
    fun j(): Int
    fun k(): Int
    fun l(): Int
}

actual interface Sink {
    fun a(): Int
    fun b(): Int
    fun c(): Int
    fun d(): Int
    fun e(): Int
    fun f(): Int
    fun g(): Int
    fun h(): Int
    fun i(): Int
    fun j(): Int
    fun k(): Int
    fun l(): Int
}
