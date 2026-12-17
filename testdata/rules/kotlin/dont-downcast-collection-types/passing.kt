class Reader(private val names: List<String>, private val open: MutableList<String>) {
    fun copy(): MutableList<String> = names.toMutableList()

    fun same(): MutableList<String> = open as MutableList<String>

    val note = "names as MutableList<String>"

    // names as MutableList<String> shares the list with its owner
    fun list(value: List<String>): List<String> = value as List<String>
}
