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
