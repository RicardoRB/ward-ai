import java.io.OutputStream
import java.io.PrintStream
import java.io.PrintWriter
import org.example.Sheet as Page

class Printer {
    fun println(value: String) {}

    fun write(logger: Printer) {
        logger.println("through a receiver")
        println("the member of this class")
    }
}

class Texts {
    val call = "println(value)"

    // println(value) is what the shell script runs
    fun run() = call
}

class Composer {
    fun print(value: Int) {}

    fun print(value: String) {}

    inner class Entry {
        fun write() {
            print(1)
        }
    }
}

object Terminal {
    fun print(value: String) {}

    fun prompt() = print("> ")
}

class Screen {
    companion object {
        fun println(value: String) {}
    }

    fun clear() = println("")
}

open class Sink {
    fun print(value: String) {}
}

class FileSink : Sink() {
    fun flush() = print("")
}

val listener = object : Sink() {
    fun receive(text: String) = print(text)
}

class Report(target: OutputStream) : PrintStream(target) {
    fun header() {
        println("report")
    }
}

fun PrintWriter.dump() {
    println("state")
}

fun save(writer: PrintWriter) {
    with(writer) { println("saved") }
    writer.apply { print("done") }
}

fun relay(println: (String) -> Unit) {
    println("to the caller")
}

fun <T> T.trace() {
    println("a type parameter may have anything")
}

fun Gauge.read() {
    println("an unread receiver may have the name")
}

class Journal {
    fun print(line: String) {}
}

fun record(journal: Journal) {
    with(journal) { print("through with") }
    journal.apply { print("through apply") }
}

// A receiver that is a value, with nothing known of it, may have the name.
fun drain(sink: Drain) {
    with(sink) { println("with a value") }
    sink.apply { print("applied") }
    Spool(sink).apply { println("a call") }
    System.err.apply { println("a field path") }
    with(sink.writer) { println("a property") }
}

// An extension whose receiver stands for another type may have the name.
fun Page.flush() {
    println("an import alias")
}

typealias Ledger = org.example.Ledger

fun Ledger.flush() {
    println("a type alias")
}

fun <T : Spool> T.flush() {
    println("a bound")
}

fun <T> T.drain() where T : Spool {
    println("a bound of a where clause")
}

fun Spool.Tray.flush() {
    println("a nested type")
}

object Spooler {
    fun Spool.flushed() {
        println("an extension inside an object")
    }
}
