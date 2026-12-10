final class Guard {
  void arms(int code, String message) {
    switch (code) {
      case 400 -> new BadRequestException(message);
      default -> { }
    }
  }

  void blockArm(int code, String message) {
    final Object ignored =
        switch (code) {
          case 1 -> {
            new IllegalStateException(message);
            yield "one";
          }
          default -> "other";
        };
  }

  static final class BadRequestException extends RuntimeException {
    BadRequestException(String message) {
      super(message);
    }
  }
}
