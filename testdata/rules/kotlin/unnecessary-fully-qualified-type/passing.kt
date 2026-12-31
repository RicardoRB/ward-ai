package fixture.model

import java.net.Socket
import java.util.Date

typealias StringBuilder = java.lang.StringBuilder

fun open(socket: Socket): fixture.model.Socket = fixture.model.Socket()

class Event(
    val at: Date,
    val stamp: java.sql.Timestamp,
    val other: java.sql.Date,
    val scoped: Owner.Kind,
)

val text = "java.util.Date"
// val x: java.util.Date

fun mapped(a: java.lang.Long, b: java.lang.String, c: java.lang.Double, d: java.lang.Number): java.lang.Boolean? = null
