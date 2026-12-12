import java.security.KeyPairGenerator;
import java.security.Signature;

class Signing {
  Signature digest() throws Exception {
    return Signature.getInstance("SHA256withDSA");
  }

  KeyPairGenerator keys() throws Exception {
    return KeyPairGenerator.getInstance("DSA");
  }

  Signature fixedFormat() throws Exception {
    return Signature.getInstance("SHA256withDSAinP1363Format", "SUN");
  }
}
