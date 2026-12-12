class Hashing {
  Object fewRounds(char[] password, byte[] salt) {
    return new PBEKeySpec(password, salt, 1000, 256);
  }
}
