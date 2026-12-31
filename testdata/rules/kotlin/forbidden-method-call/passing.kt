import java.io.OutputStream
import java.io.PrintStream
import java.io.PrintWriter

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
