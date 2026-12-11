package fixture.model

import java.util.Date

class Event(
    val at: Date,
    val stamp: java.sql.Timestamp,
    val other: java.sql.Date,
    val scoped: Owner.Kind,
)

val text = "java.util.Date"
// val x: java.util.Date
