class App {
    fun f(q: String?) {
        if (q != null) {
            val b = q?.length
        }
    }
}

class Nullable {
    fun g(s: String?) = s?.length
    fun <T> h(t: T) = t?.hashCode()
}

class Socket(val path: String)

class User(val name: String)

class Call {
    fun <T : Any> principal(): T? = null
}

interface Handler {
    fun handle(value: String?)
}

class Shapes : Handler {
    fun inTemplate(socket: Socket?) = "${socket?.path}"
    fun genericResult(call: Call) {
        val m = call.principal<User>()
        m?.name
    }
    fun throwableCause(e: Throwable) {
        e.cause?.message
        val c = e.cause
        c?.message
    }
    override fun handle(value: String?) {
        value?.length
    }
}
