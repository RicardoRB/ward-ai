class Keying {
  Object aes() {
    return new SecretKeySpec("0123456789abcdef".getBytes(), "AES");
  }
}
