import com.auth0.jwt.algorithms.Algorithm;
import io.jsonwebtoken.security.Keys;
import javax.crypto.spec.SecretKeySpec;

class Keying {
  Object aes() {
    return new SecretKeySpec("0123456789abcdef".getBytes(), "AES");
  }

  Object jwt() {
    return Keys.hmacShaKeyFor("a-very-long-secret-key-0123456789".getBytes());
  }

  Object auth() {
    return Algorithm.HMAC256("secret");
  }
}
