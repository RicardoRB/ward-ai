package example

@Experimental
context(scope: Scope<P>)
public val <P : Any> Call.principal: P
    get() = scope.read(this)

@Experimental
@Another
context(Logger)
internal var <T> List<T>.tracked: Int
    get() = size
    set(value) {}

@Experimental
context(scope: Scope)
public fun <P : Any> Call.fetch(): P = scope.read(this)

@Experimental
context(Logger, Clock)
val stamp: Long = 0

context(Logger)
@Experimental
val flipped: Int = 1

class Holder {
    @Experimental
    context(scope: Scope)
    private val member: Int get() = 1
}
