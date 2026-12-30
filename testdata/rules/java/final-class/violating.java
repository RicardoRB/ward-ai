class Util {
  private Util() {
  }
}

class Base {
  private Base() {
  }
}

final class Leaf {
  private Leaf() {
  }
}

class Created {
  private Created() {
  }

  static final Object PLAIN = new Created();
  static final Object OTHER = new Object() {};
}
