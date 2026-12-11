class C {
    @inline(__always) func f() {}
    dynamic func g() {}
}
// @inline(__always) dynamic func f() {}
let ward1032_0 = "@inline(__always) dynamic func f() {}"
