class Signing {
  Object digest() throws Exception {
    return Signature.getInstance("SHA256withDSA");
  }
}
