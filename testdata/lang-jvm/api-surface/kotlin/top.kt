package shop.api

import java.time.Instant

val started: Instant? = null

internal fun helper(at: Instant): String = at.toString()

fun Instant.later(seconds: Long): Instant = plusSeconds(seconds)
