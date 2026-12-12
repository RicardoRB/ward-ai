class WithConstructor {
  final int value;

  WithConstructor(int value) {
    this.value = value;
  }
}

class Helpers {
  static int twice(int value) {
    return value * 2;
  }

  static final int LIMIT = 3;
}

interface Contract {
  void run();
}

enum Mode { ON, OFF }

record Pair(int left, int right) {}

// class Lonely { int value; }
class Quoted {
  Quoted() { }

  String text = "class Lonely { int value; }";
}
