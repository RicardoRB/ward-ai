package fixture

fun send(key: String) = key.length

fun run() {
    send("user-name")
    send("user-name")
    send("user-name")
    send("other")
    send("")
    send("")
    send("")
    send("")
    // send("user-name") send("user-name") send("user-name") send("user-name")
}

@Anno("repeated")
@Anno("repeated")
@Anno("repeated")
@Anno("repeated")
class Annotated
