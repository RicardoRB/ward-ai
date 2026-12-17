final class Check {
  int pick(int mode) {
    int value = 0;
    switch (mode) {
      case 1:
        value = 1;
        break;
      default:
        throw new IllegalStateException();
    }
    return value;
  }
}

final class Steps {
  boolean allowed(int from, int to) {
    switch (to) {
      case 1:
        return from == 0;
      default:
        throw new IllegalStateException();
    }
  }
}

final class QuotedJavaSfDeadStoreDueToSwitchFallthroughToThrow {
  // switch (mode) {
  private String quoted = "switch (mode) {";
}
