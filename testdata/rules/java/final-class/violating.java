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

class Shape {
  private Shape() {
  }
}

class Holder {
  static class Shape {
    private Shape() {
    }
  }

  static final Object PART = new Shape() {};
}

class Widget {
  private Widget() {
  }

  static final Object OTHER = new other.Widget() {};
}
