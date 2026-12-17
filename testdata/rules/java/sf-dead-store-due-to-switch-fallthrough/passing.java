final class Check {
  int pick(int mode) {
    int value = 0;
    switch (mode) {
      case 1:
        value = 1;
        break;
      case 2:
        value = 2;
        break;
      default:
        break;
    }
    return value;
  }
}

final class Steps {
  enum Step { START, MIDDLE, END }

  boolean allowed(Step from, Step to) {
    switch (to) {
      case MIDDLE:
        return from == Step.START;
      case END:
        return from == Step.MIDDLE;
      default:
        return false;
    }
  }

  boolean other(int from, int to) {
    switch (to) {
      case 1:
        return from != 0;
      case 2:
        return from <= 3;
      case 3:
        throw new IllegalStateException();
      default:
        return false;
    }
  }
}

final class QuotedJavaSfDeadStoreDueToSwitchFallthrough {
  // switch (mode) {
  private String quoted = "switch (mode) {";
}
