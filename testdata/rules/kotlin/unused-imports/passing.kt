package demo

import java.io.File
import java.io.IOException
import java.nio.file.Path as P
import java.util.*
import kotlin.properties.ReadOnlyProperty
import demo.ext.component1
import demo.ext.getValue
import demo.ext.plus
import demo.ext.assign
import demo.ext.describe
import java.util.concurrent.TimeUnit
import org.junit.Test
import kotlin.test.Ignore
import demo.burst.InterceptTest
import demo.ext.Marker
import demo.GREETING
import demo.SUFFIX
import demo.RAW
import demo.BLOCK

/** Opens a file; see [IOException] and [TimeUnit]. */
fun open(p: P): ReadOnlyProperty<Any?, String>? = null

fun use(f: File?, x: String?) = x?.describe()

class Checks {
  @InterceptTest
  val interceptor = Any()

  @Test fun inline() {}

  @Ignore
  @Test
  fun skipped() {}

  fun marked(): Any = @Marker object {}
}

fun greet(name: String) = "$GREETING $name"

fun key(name: String) = "$SUFFIX$name" + """$RAW$name ${BLOCK}"""
