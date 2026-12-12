import org.bouncycastle.crypto.params.Argon2Parameters;
import org.springframework.security.crypto.argon2.Argon2PasswordEncoder;

class Hashing {
  Object smallMemory() {
    return new Argon2PasswordEncoder(16, 32, 1, 4096, 3);
  }

  Object oneIteration() {
    return new Argon2PasswordEncoder(16, 32, 1, 65536, 1);
  }

  Object lowMemory(Argon2Parameters.Builder builder) {
    return builder.withMemoryAsKB(1024);
  }

  Object oneRound(Argon2Parameters.Builder builder) {
    return builder.withIterations(1);
  }
}
