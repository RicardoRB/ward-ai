package demo

import java.io.File
import java.util.Locale as Loc
import java.net.URI
import java.util.List
import java.util.UUID
import demo.ESCAPED
import demo.WRITTEN

fun f(): URI = URI.create("a")

// a plain comment about List does not use the import

val escaped = "\$ESCAPED"
val plain = "WRITTEN"
