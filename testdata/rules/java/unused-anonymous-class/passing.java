final class T {
  void run() {
    Object o = new Object() {};
    new Thread() {}.start();
  }
}

final class QuotedJavaUnusedAnonymousClass {
  // new Object() {};
  private String quoted = "new Object() {};";
}
