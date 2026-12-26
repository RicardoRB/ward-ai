@FunctionalInterface
interface Reader {
  String read();

  static Reader empty() {
    return () -> "";
  }
}

interface Mixed {
  default int one() {
    return 1;
  }

  static int two() {
    return 2;
  }
}

interface Constants {
  int LIMIT = 4;
}

interface Derived extends Reader {
  static int three() {
    return 3;
  }
}

// interface Fake { static int none() { return 0; } }
class Quoted {
  String text = "interface Fake { static int none() { return 0; } }";
}
