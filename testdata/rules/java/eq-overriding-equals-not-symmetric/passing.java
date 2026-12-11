class Special extends Base {
  public boolean equals(Object other) {
    return other != null && getClass() == other.getClass() && super.equals(other);
  }
}

class Counter extends Number {
  private long count;

  public boolean equals(Object other) {
    return other instanceof Counter && ((Counter) other).count == count;
  }
}

class Worker extends Thread {
  public boolean equals(Object other) {
    return other instanceof Worker;
  }
}

class Semaphores {
  private static class Acquirer extends Thread {}

  private static final class EqualAcquirer extends Acquirer {
    @Override
    public boolean equals(final Object other) {
      return other instanceof EqualAcquirer;
    }
  }
}

abstract class Plain {
  abstract String id();
}

class Leaf extends Plain {
  private final String id;

  Leaf(String id) {
    this.id = id;
  }

  String id() {
    return id;
  }

  @Override
  public boolean equals(final Object other) {
    return other instanceof Leaf && ((Leaf) other).id.equals(id);
  }
}

class Outer extends Plain {
  String id() {
    return "outer";
  }

  static final class Inner extends Plain {
    String id() {
      return "inner";
    }

    @Override
    public boolean equals(Object other) {
      return other instanceof Inner;
    }
  }
}

class Holder extends Base {
  static final class Own {
    @Override
    public boolean equals(Object other) {
      return other instanceof Own;
    }
  }
}
