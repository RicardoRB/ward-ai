final class Check {
  void test(String name) {
    name.trim();
  }

  void pick(int mode, String name) {
    switch (mode) {
      case 1 -> name.trim();
      default -> { }
    }
  }
}

final class Wasted {
  void waste(boolean flag) {
    Integer.valueOf(5);
    Boolean.parseBoolean("x");
    Double.valueOf(1.5);
  }
}
