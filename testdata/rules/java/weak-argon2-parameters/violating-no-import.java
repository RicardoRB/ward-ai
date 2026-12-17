class Hashing {
  Object smallMemory(Object builder) {
    return new Argon2PasswordEncoder(16, 32, 1, 4096, 3);
  }
}
