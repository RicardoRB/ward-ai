package fixture

import org.springframework.security.crypto.argon2.Argon2PasswordEncoder

fun f() {
    val a = Argon2PasswordEncoder(16, 32, 1, 4096, 3)
    val b = Argon2PasswordEncoder(16, 32, 1, 19456, 1)
    val c = Argon2Parameters.Builder(Argon2Parameters.ARGON2_id).withMemoryAsKB(1024).build()
    val d = Argon2Parameters.Builder(Argon2Parameters.ARGON2_id).withIterations(1).build()
}
