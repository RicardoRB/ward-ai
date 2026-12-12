final class Spinner {
  void spin(boolean ready) {
    while (ready) {
      break;
    }
    while (true) {
      break;
    }
    do {
      spin(ready);
    } while (ready);
  }
}

final class QuotedJavaWhileLoopWithLiteralBoolean {
  // while (false) {
  private String quoted = "while (false) {";
}
