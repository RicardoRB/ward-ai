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
