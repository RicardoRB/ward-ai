package demo;

final class Checks {
  boolean a(int x) {
    return 1 == x;
  }

  boolean b(String s) {
    return null != s;
  }

  boolean c(String s) {
    return "yes" == s;
  }
}
