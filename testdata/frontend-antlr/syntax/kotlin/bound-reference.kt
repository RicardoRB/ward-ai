package example

class Share {
    fun share(value: Int) = value

    fun use() = apply(this::share)

    fun other() = make()::share

    fun type() = make()::class

    fun make() = Share()

    fun apply(f: (Int) -> Int) = f(1)
}
