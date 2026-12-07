package example

context(c: Context)
val Int.x: String get() = "a"

context(_: Context)
val Int.y: String get() = "b"
