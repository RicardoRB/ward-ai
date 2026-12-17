import java.security.SecureRandom;
import javax.crypto.spec.IvParameterSpec;

class Ivs {
  IvParameterSpec random() {
    byte[] iv = new byte[16];
    new SecureRandom().nextBytes(iv);
    return new IvParameterSpec(iv);
  }
}

final class QuotedJavaStaticIv {
  // return new IvParameterSpec("0123456789abcdef".getBytes());
  private String quoted = "return new IvParameterSpec(\"0123456789abcdef\".getBytes());";
}
