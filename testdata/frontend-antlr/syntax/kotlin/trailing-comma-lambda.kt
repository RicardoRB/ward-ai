package example

fun h() = combine(a, b, ::Pair,
) { x, y -> x }

fun i() {
    combine(
        a,
        b,
    ) { x -> x }
    val z = combine(a, b,) { x -> x }
    call(1, 2, ) { }
    call(
        1,
        2, // trailing
    ) { }
    call(a, { it }, ) { }
    call<Int,>(1,) { }
    call(a = 1, b = 2,) label@{ }
    call(*args, ) { }
    Foo(1, ) { }
    foo.bar(1, ) { }
    foo?.bar(1, )?.baz(2, ) { x }
}

class K : Base(1, ) {
    @Ann(1, ) fun f() {}
}
