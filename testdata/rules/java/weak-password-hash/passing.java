import javax.crypto.spec.PBEKeySpec;
import org.springframework.security.crypto.bcrypt.BCryptPasswordEncoder;

class Hashing {
  Object manyRounds(char[] password, byte[] salt) {
    return new PBEKeySpec(password, salt, 310000, 256);
  }

  Object chosen(char[] password, byte[] salt, int rounds) {
    return new PBEKeySpec(password, salt, rounds, 256);
  }

  Object costly() {
    return new BCryptPasswordEncoder(12);
  }

  Object defaults() {
    return new BCryptPasswordEncoder();
  }
}

final class QuotedRounds {
  // new PBEKeySpec(password, salt, 1000, 256)
  private String quoted = "new PBEKeySpec(password, salt, 1000, 256)";
}
