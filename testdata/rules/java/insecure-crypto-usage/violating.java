final class Violating {
  Object run() throws Exception {
    return javax.crypto.Cipher.getInstance("DES");
  }
}

final class Padded {
  Object run() throws Exception {
    return javax.crypto.Cipher.getInstance("RSA/ECB/PKCS1Padding"); // hit
  }
}

final class WeakOaep {
  Object run(int kind) throws Exception {
    if (kind == 0) {
      return javax.crypto.Cipher.getInstance("RSA/ECB/OAEPWithMD5AndMGF1Padding"); // hit
    }
    if (kind == 1) {
      return javax.crypto.Cipher.getInstance("RSA/ECB/OAEPWithSHA-1AndMGF1Padding"); // hit
    }
    return javax.crypto.Cipher.getInstance("RSA/ECB/OAEPPadding"); // hit: SHA-1 by default
  }
}
