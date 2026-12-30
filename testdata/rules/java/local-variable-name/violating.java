final class Locals {
  int run() {
    int Local_X = 1;
    return Local_X;
  }
}

final class Underscored {
  void run() {
    int _x = 1;
    int __ = 2;
  }
}

final class Doubled {
  void run() {
    int _1 = 1;
  }
}
