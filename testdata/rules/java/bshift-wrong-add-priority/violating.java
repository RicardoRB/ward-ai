final class Shift {
  int wide(int flags) {
    return flags << 2 + 1;
  }

  int narrow(int flags, int width) {
    return flags >> width - 1;
  }

  long mix(long high, int amount) {
    return high << 64 - amount;
  }

  int signed(int flags, int width) {
    return flags >>> width - 1;
  }
}
