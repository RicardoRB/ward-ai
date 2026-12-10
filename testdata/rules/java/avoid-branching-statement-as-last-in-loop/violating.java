class Scan {
  void first(int[] values) {
    for (int value : values) {
      if (value > 0) {
        log(value);
      }
      break;
    }
  }

  void log(int value) {}
}

class Inner {
  void nested(int[] values) {
    for (int value : values) {
      for (int other : values) {
        if (other > 0) {
          continue;
        }
      }
      break;
    }
  }
}
