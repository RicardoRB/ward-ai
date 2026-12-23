enum Color {
  RED,
  BLUE
}

final class Pick {
  int code(Color color) {
    switch (color) {
      case RED:
        return 1;
      case BLUE:
        break;
      default:
        return 0;
    }
    return 2;
  }
}

final class Assigned {
  private int tone;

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

  void initialized(Color color) {
    int code = 0;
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

  void written(Color color) {
    int code;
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
    code = 3;
    use(code);
  }

  void called(Color color) {
    switch (color) {
      case RED:
        use(1);
        break;
      case BLUE:
        use(2);
        break;
      default:
        throw new IllegalStateException();
    }
    use(3);
  }

  void use(int code) {}
}

final class Completes {
  void all(Color color) {
    switch (color) {
      case RED:
        return;
      case BLUE:
        return;
      default:
        throw new IllegalStateException();
    }
  }

  int after(Color color) {
    switch (color) {
      case RED:
        return 1;
      case BLUE:
        return 2;
      default:
        break;
    }
    throw new IllegalStateException();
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
    }
    return 3;
  }
}
