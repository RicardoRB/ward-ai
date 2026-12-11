package demo;

import java.util.concurrent.TimeUnit;

final class Positions {
  // unit.ordinal() depends on the order of the constants
  static final String TEXT = "unit.ordinal()";

  String name(TimeUnit unit) {
    return unit.name();
  }

  int size(java.util.List<String> items) {
    return items.size();
  }
}
