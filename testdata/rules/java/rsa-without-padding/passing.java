import javax.crypto.Cipher;

class Rsa {
  Cipher oaep() throws Exception {
    return Cipher.getInstance("RSA/ECB/OAEPWithSHA-256AndMGF1Padding");
  }
}

final class QuotedJavaRsaWithoutPadding {
  // return Cipher.getInstance("RSA/ECB/NoPadding");
  private String quoted = "return Cipher.getInstance(\"RSA/ECB/NoPadding\");";
}
