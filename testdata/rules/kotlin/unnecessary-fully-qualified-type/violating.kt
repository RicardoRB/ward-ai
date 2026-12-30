package fixture.model

import java.util.Date
import java.util.concurrent.atomic.AtomicInteger

class Event(val at: java.util.Date, val count: java.util.concurrent.atomic.AtomicInteger) {
    val own: fixture.model.Owner? = null
    val text: kotlin.String = ""
    val items: kotlin.collections.List<String> = emptyList()
}

fun same(a: java.lang.StringBuilder) = a
