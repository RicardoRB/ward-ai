final class Hashes {
  void fail() {
    new IllegalStateException("bad");
  }

  void arms(int code, String message) {
    switch (code) {
      case 400 -> new IllegalArgumentException(message);
      default -> { }
    }
  }
}
