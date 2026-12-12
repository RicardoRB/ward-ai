import org.bouncycastle.crypto.params.Argon2Parameters;
import org.springframework.security.crypto.argon2.Argon2PasswordEncoder;

class Hashing {
  Object strong() {
    return new Argon2PasswordEncoder(16, 32, 1, 19456, 2);
  }

  Object stronger() {
    return new Argon2PasswordEncoder(16, 32, 1, 65536, 3);
  }

  Object memory(Argon2Parameters.Builder builder) {
    return builder.withMemoryAsKB(65536).withIterations(3);
  }

  Object chosen(Argon2Parameters.Builder builder, int memory) {
    return builder.withMemoryAsKB(memory);
  }
}

final class QuotedArgon {
  // new Argon2PasswordEncoder(16, 32, 1, 4096, 3)
  private String quoted = "new Argon2PasswordEncoder(16, 32, 1, 4096, 3)";
}
