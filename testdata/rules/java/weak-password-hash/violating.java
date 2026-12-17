import javax.crypto.spec.PBEKeySpec;
import org.springframework.security.crypto.bcrypt.BCryptPasswordEncoder;

class Hashing {
  Object fewRounds(char[] password, byte[] salt) {
    return new PBEKeySpec(password, salt, 1000, 256);
  }

  Object separated(char[] password, byte[] salt) {
    return new PBEKeySpec(password, salt, 10_000, 256);
  }

  Object cheap() {
    return new BCryptPasswordEncoder(4);
  }
}
