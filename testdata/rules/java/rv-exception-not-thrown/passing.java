import java.util.function.Supplier;

final class Hashes {
  void fail() {
    throw new IllegalStateException("bad");
  }

  RuntimeException answer(int code, String message) {
    return switch (code) {
      case 400 -> new BadRequest(message);
      default -> new Failure(message);
    };
  }

  Supplier<RuntimeException> lazy(String message) {
    return () -> new Failure(message);
  }

  RuntimeException direct(String message) {
    return new Failure(message);
  }

  static final class BadRequest extends RuntimeException {
    BadRequest(String message) {
      super(message);
    }
  }

  static final class Failure extends RuntimeException {
    Failure(String message) {
      super(message);
    }
  }
}

final class QuotedJavaRvExceptionNotThrown {
  // new IllegalStateException("bad");
  private String quoted = "new IllegalStateException(\"bad\");";
}
