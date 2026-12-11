class Passing {
  void run(int kind) {
    switch (kind) {
      case 1: {
        int doubled = kind * 2;
        go(doubled);
        break;
      }
      case 2: {
        class Local {}
        go(new Local().hashCode());
        break;
      }
      default:
        break;
    }
  }

  void go(int value) {
  }
}
