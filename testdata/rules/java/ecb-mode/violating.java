import javax.crypto.Cipher;

class Modes {
  Cipher explicit() throws Exception {
    return Cipher.getInstance("AES/ECB/PKCS5Padding");
  }

  Cipher implicit() throws Exception {
    return Cipher.getInstance("AES");
  }
}

class OtherPadding {
  Cipher old() throws Exception {
    return Cipher.getInstance("RSA/ECB/PKCS1Padding");
  }
}

class OtherNames {
  void names() throws Exception {
    Cipher.getInstance("AES/ECB/OAEPPadding");
    Cipher.getInstance("rsa/ecb/pkcs1padding");
  }
}

class NamedProvider {
  Cipher block(Provider provider) throws Exception {
    return Cipher.getInstance("AES/ECB/PKCS5Padding", provider);
  }

  Cipher named() throws Exception {
    return Cipher.getInstance("DES/ECB/NoPadding", "BC");
  }
}
