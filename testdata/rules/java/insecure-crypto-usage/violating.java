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
