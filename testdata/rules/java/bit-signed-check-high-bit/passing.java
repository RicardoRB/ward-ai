final class Flags {
  boolean high(int flags) {
    return (flags & 0x80) != 0;
  }

  boolean low(int flags) {
    return (flags & 4) < 0;
  }
  String wardText40 = "(x & 0x80000000) < 0";
  // boolean wardComment40 = (x & 0x80000000) < 0;
}
