enum Color {
  RED,
  BLUE
}

final class Pick {
  int code(Color color) {
    switch (color) {
      case RED:
        return 1;
      default:
        return 0;
    }
  }
}

final class Assigned {
  private final int tone;

  Assigned(Color color) {
    switch (color) {
      case RED:
        tone = 1;
        break;
      case BLUE:
        tone = 2;
        break;
      default:
        throw new IllegalStateException();
    }
  }

  void local(Color color) {
    final int code;
    switch (color) {
      case RED:
        code = 1;
        break;
      case BLUE:
        code = 2;
        break;
      default:
        throw new IllegalStateException();
    }
    use(code);
  }

  void nested(Color color, boolean on) {
    int code;
    if (on) {
      switch (color) {
        case RED:
          code = 1;
          break;
        case BLUE:
          code = 2;
          break;
        default:
          return;
      }
      use(code);
    }
  }

  void use(int code) {}
}

final class Completes {
  int thrown(Color color) {
    switch (color) {
      case RED:
        throw new IllegalArgumentException();
      case BLUE:
        throw new UnsupportedOperationException();
      default:
        fail();
        return 0;
    }
  }

  int returned(Color color) {
    switch (color) {
      case RED:
        return 1;
      case BLUE:
        return 2;
      default:
        return 0;
    }
  }

  int branch(Color color, boolean on) {
    if (on) {
      switch (color) {
        case RED:
          return 1;
        case BLUE:
          return 2;
        default:
          return 0;
      }
    } else {
      return 3;
    }
  }

  int guarded(Color color) {
    try {
      switch (color) {
        case RED:
          return 1;
        case BLUE:
          return 2;
        default:
          throw new IllegalStateException();
      }
    } finally {
      fail();
    }
  }

  int yielded(Color color, int kind) {
    return switch (kind) {
      case 0 -> {
        switch (color) {
          case RED:
            yield 1;
          case BLUE:
            yield 2;
          default:
            yield 3;
        }
      }
      default -> 0;
    };
  }

  void fail() {}
}
