package fixture

import javax.crypto.spec.PBEKeySpec

fun f(password: CharArray, salt: ByteArray) {
    val a = PBEKeySpec(password, salt, 1000, 256)
    val b = PBEKeySpec(password, salt, 65536, 256)
    val c = BCryptPasswordEncoder(4)
}
