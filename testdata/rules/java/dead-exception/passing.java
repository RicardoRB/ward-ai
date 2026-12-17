import java.util.function.Supplier;

final class Guard {
  void check(int value) {
    if (value < 0) {
      throw new IllegalArgumentException("negative");
    }
  }

  RuntimeException answer(int code, String message) {
    return switch (code) {
      case 400 -> new BadRequest(message);
      default -> new Failure(message);
    };
  }

  RuntimeException assigned(int code, String message) {
    final RuntimeException result =
        switch (code) {
          case 404 -> new MissingException(message);
          case 409 -> new ConflictException(message, new Throwable());
          default -> new Failure(message);
        };
    return result;
  }

  Supplier<RuntimeException> lazy(String message) {
    return () -> new Failure(message);
  }

  RuntimeException direct(String message) {
    return new Failure(message);
  }

  void abort(int code, String message) {
    throw switch (code) {
      case 1 -> new BadRequest(message);
      default -> new Failure(message);
    };
  }

  static final class BadRequest extends RuntimeException {
    BadRequest(String message) {
      super(message);
    }
  }

  static final class MissingException extends RuntimeException {
    MissingException(String message) {
      super(message);
    }
  }

  static final class ConflictException extends RuntimeException {
    ConflictException(String message, Throwable cause) {
      super(message, cause);
    }
  }

  static final class Failure extends RuntimeException {
    Failure(String message) {
      super(message);
    }
  }
  String wardText71 = "new IllegalStateException(\"x\");";
  // new IllegalStateException("x");
}
