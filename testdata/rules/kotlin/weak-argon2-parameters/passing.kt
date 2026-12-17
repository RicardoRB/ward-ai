package fixture

import org.springframework.security.crypto.argon2.Argon2PasswordEncoder

fun f() {
    val a = Argon2PasswordEncoder(16, 32, 1, 19456, 2)
    val b = Argon2PasswordEncoder(16, 32, 1, 65536, 3)
    val c = Argon2Parameters.Builder(Argon2Parameters.ARGON2_id).withMemoryAsKB(65536).build()
    val d = Argon2Parameters.Builder(Argon2Parameters.ARGON2_id).withIterations(3).build()
    // val e = Argon2PasswordEncoder(16, 32, 1, 4096, 1)
    val text = "Argon2PasswordEncoder(16, 32, 1, 4096, 1)"
}
