package demo;

final class Checks {
  boolean a(boolean x) {
    return x == true;
  }

  boolean b(boolean flag) {
    return flag != false;
  }

  boolean c(boolean x) {
    return true == x;
  }
}
