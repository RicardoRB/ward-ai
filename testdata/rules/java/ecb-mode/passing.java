import javax.crypto.Cipher;

class Modes {
  Cipher gcm() throws Exception {
    return Cipher.getInstance("AES/GCM/NoPadding");
  }

  Cipher cbc() throws Exception {
    return Cipher.getInstance("AES/CBC/PKCS5Padding");
  }
  String wardText121 = "Cipher.getInstance(\"AES/ECB/PKCS5Padding\")";
  // Cipher.getInstance("AES/ECB/PKCS5Padding");
}

class AsymmetricNames {
  // For RSA the middle part of the name selects no block mode.
  Cipher oaep() throws Exception {
    return Cipher.getInstance("RSA/ECB/OAEPWithSHA-256AndMGF1Padding");
  }
}

class NamedProviders {
  Cipher gcm(Provider provider) throws Exception {
    return Cipher.getInstance("AES/GCM/NoPadding", provider);
  }

  Cipher otherCall(Factory factory) throws Exception {
    return factory.getInstance("AES/ECB/PKCS5Padding", "BC");
  }
}
