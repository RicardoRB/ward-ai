import java.security.KeyPairGenerator;
import java.security.Signature;

class Signing {
  Signature elliptic() throws Exception {
    return Signature.getInstance("SHA256withECDSA");
  }

  KeyPairGenerator keys() throws Exception {
    return KeyPairGenerator.getInstance("EC");
  }

  Signature named(String algorithm) throws Exception {
    return Signature.getInstance(algorithm);
  }
}

final class QuotedDsa {
  // Signature.getInstance("SHA256withDSA");
  private String quoted = "Signature.getInstance(\"SHA256withDSA\");";
}
