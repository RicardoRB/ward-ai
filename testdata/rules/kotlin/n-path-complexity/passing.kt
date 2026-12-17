fun check(flags: List<Boolean>) {
    if (flags[0]) {
        step0()
    }
    if (flags[1]) {
        step1()
    }
    if (flags[2]) {
        step2()
    }
    if (flags[3]) {
        step3()
    }
    if (flags[4]) {
        step4()
    }
    if (flags[5]) {
        step5()
    }
    if (flags[6]) {
        step6()
    }
    val note = "if (flags[9]) { step9() }"
    // if (flags[9]) { step9() } would double the paths
}

fun stream(flags: List<Boolean>): Reader {
    return object : Reader() {
        override fun first(): Int {
            if (flags[0]) { step0() }
            if (flags[1]) { step1() }
            if (flags[2]) { step2() }
            if (flags[3]) { step3() }
            if (flags[4]) { step4() }
            return 0
        }
        override fun second(): Int {
            if (flags[0]) { step0() }
            if (flags[1]) { step1() }
            if (flags[2]) { step2() }
            if (flags[3]) { step3() }
            if (flags[4]) { step4() }
            return 0
        }
        override fun third(): Int {
            if (flags[0]) { step0() }
            if (flags[1]) { step1() }
            if (flags[2]) { step2() }
            if (flags[3]) { step3() }
            if (flags[4]) { step4() }
            return 0
        }
        override fun fourth(): Int {
            if (flags[0]) { step0() }
            if (flags[1]) { step1() }
            if (flags[2]) { step2() }
            if (flags[3]) { step3() }
            if (flags[4]) { step4() }
            return 0
        }
        override fun fifth(): Int {
            if (flags[0]) { step0() }
            if (flags[1]) { step1() }
            if (flags[2]) { step2() }
            if (flags[3]) { step3() }
            if (flags[4]) { step4() }
            return 0
        }
    }
}
