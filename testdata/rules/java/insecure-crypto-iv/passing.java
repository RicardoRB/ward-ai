import javax.crypto.spec.IvParameterSpec;
class Vectors {
  IvParameterSpec a(byte[] iv) {
    return new IvParameterSpec(iv);
  }
  String wardText194 = "new IvParameterSpec(\"0123456789abcdef\".getBytes())";
  // new IvParameterSpec("0123456789abcdef".getBytes());
}
