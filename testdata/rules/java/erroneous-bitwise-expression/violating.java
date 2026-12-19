class Mask {
  static final int READ = 1;
  static final int WRITE = 2;

  int both() {
    return READ & WRITE;
  }

  int literals() {
    return 1 & 4;
  }

  long wide(long flags) {
    return 0x10L & 0x01L;
  }
}
