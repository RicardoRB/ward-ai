class MaskPassing {
  static final int READ = 1;
  static final int WRITE = 2;
  static final int ALL = 3;

  int combined() {
    return READ | WRITE;
  }

  int overlapping() {
    return ALL & WRITE;
  }

  int zeroOnPurpose() {
    return READ & 0;
  }

  int variable(int flags) {
    return flags & WRITE;
  }

  int same() {
    return READ & READ;
  }
}
