package fixture

import java.io.Serializable

class Payload(val id: Int) : Serializable {
    companion object {
        private const val serialVersionUID: Long = 1L
    }
}

interface Subclassable : Serializable

data class Record(val a: Int) : Serializable {
    companion object {
        private const val serialVersionUID: Long = 1L
    }
}
// class Payload(val id: Int) : Serializable
val ward1032_0 = "class Payload(val id: Int) : Serializable"
