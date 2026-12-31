final class Passing {
  Object run() throws Exception {


    return javax.crypto.Cipher.getInstance("AES/GCM/NoPadding");
  }
}

final class Asymmetric {
  Object run() throws Exception {
    return javax.crypto.Cipher.getInstance("RSA/ECB/OAEPWithSHA-256AndMGF1Padding");
  }
}
