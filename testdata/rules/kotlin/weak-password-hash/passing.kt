package fixture

import javax.crypto.spec.PBEKeySpec

fun f(password: CharArray, salt: ByteArray) {
    val a = PBEKeySpec(password, salt, 600000, 256)
    val b = PBEKeySpec(password, salt, 100000, 256)
    val c = BCryptPasswordEncoder(12)
    val d = BCryptPasswordEncoder()
    // val e = PBEKeySpec(password, salt, 1000, 256)
    val text = "PBEKeySpec(password, salt, 1000, 256)"
}
