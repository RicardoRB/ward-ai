package demo;

import java.util.concurrent.TimeUnit;

final class Positions {
  int position(TimeUnit unit) {
    return unit.ordinal();
  }
}

final class Numbers {
  private int last;

  int passed(TimeUnit unit) {
    return Math.abs(unit.ordinal());
  }

  boolean compared(TimeUnit unit, int[] slots) {
    return unit.ordinal() < slots.length;
  }

  void stored(TimeUnit unit) {
    last = unit.ordinal();
  }

  int offset(TimeUnit unit, int[] slots) {
    return slots[unit.ordinal() + 1];
  }

  long leftOfShift(TimeUnit unit) {
    return unit.ordinal() << 2;
  }

  int alsoReturned(TimeUnit unit, int[] slots) {
    final int block = unit.ordinal() / Long.SIZE;
    slots[block] = 1;
    return block;
  }

  boolean comparedWithSize(TimeUnit unit, java.util.List<String> names) {
    int place = unit.ordinal();
    return place < names.size();
  }
}
