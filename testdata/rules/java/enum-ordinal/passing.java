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

final class Masks {
  private final long[] words = new long[4];

  long shifted(TimeUnit unit, long mask) {
    mask <<= unit.ordinal();
    mask >>= (unit.ordinal() % Long.SIZE);
    mask >>>= unit.ordinal();
    return (1L << unit.ordinal()) | (mask >> unit.ordinal()) | (mask >>> (unit.ordinal() % 8));
  }

  void indexed(TimeUnit unit, int[] slots) {
    slots[unit.ordinal()] = 1;
    words[(unit.ordinal() / Long.SIZE)] |= 1L << (unit.ordinal() % Long.SIZE);
  }

  long block(TimeUnit unit) {
    final int block = unit.ordinal() / Long.SIZE;
    if (block >= words.length) {
      return 0;
    }
    var place = unit.ordinal();
    return words.length > place ? words[block] << place : words[block];
  }
}
