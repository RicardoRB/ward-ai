class Violating {
  void run(int kind) {
    switch (kind) {
      case 1: {
        go(kind);
        break;
      }
      default:
        break;
    }
  }

  void go(int value) {
  }
}
