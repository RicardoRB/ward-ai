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
  boolean stop(Color state) {
    boolean stop;
    switch (state) {
      case BLUE:
        stop = false;
        break;
      case RED:
        stop = true;
        break;
      default:
        throw new AssertionError(state);
    }
    return stop;
  }
}
