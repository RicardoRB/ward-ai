import io.jsonwebtoken.security.Keys;
import javax.crypto.spec.SecretKeySpec;

class Keying {
  Object aes(byte[] key) {
    return new SecretKeySpec(key, "AES");
  }

  Object jwt(String secret) {
    return Keys.hmacShaKeyFor(secret.getBytes());
  }
}

final class QuotedKey {
  // new SecretKeySpec("0123456789abcdef".getBytes(), "AES")
  private String quoted = "new SecretKeySpec(\"0123456789abcdef\".getBytes(), \"AES\")";
}
