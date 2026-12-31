final class Locals {
  int run() {
    int localX = 1;
    return localX;
  }
  Locals copy() {
    Locals local = this;
    return local;
  }
}

final class Unnamed {
  void run(java.util.List<String> xs) {
    int _ = 1;
    final int _ = 2;
    for (String _ : xs) {
      int _ = 3;
    }
  }
}
