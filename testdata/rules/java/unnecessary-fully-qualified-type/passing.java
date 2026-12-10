package app;

import java.util.List;

final class Simple {
  List<String> names() {
    return null;
  }
  String label() {
    return "x";
  }
}

final class Own {
  static final int LIMIT = 1;

  int limit() {
    return Own.LIMIT;
  }
}
