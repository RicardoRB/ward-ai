import java.util.Objects;

class Point {
  private final int x;
  private final int y;
  private transient int cache;

  @Override
  public boolean equals(Object other) {
    if (!(other instanceof Point)) {
      return false;
    }
    Point that = (Point) other;
    return x == that.x && y == that.y;
  }

  @Override
  public int hashCode() {
    return Objects.hash(x, y);
  }
}

class Delegating {
  private final int id;
  private final int extra;

  @Override
  public boolean equals(Object other) {
    return other instanceof Delegating && sameKey((Delegating) other);
  }

  private boolean sameKey(Delegating other) {
    return id == other.id && extra == other.extra;
  }

  @Override
  public int hashCode() {
    return Objects.hash(id, extra);
  }
}

class Cached {
  private final int a;
  private int hashCode;

  @Override
  public boolean equals(Object other) {
    return other instanceof Cached && a == ((Cached) other).a;
  }

  @Override
  public int hashCode() {
    if (hashCode == 0) {
      hashCode = a;
    }
    return hashCode;
  }
}

class Handed {
  private final String name;

  @Override
  public boolean equals(Object other) {
    return Helper.equals(this, other);
  }

  @Override
  public int hashCode() {
    return name.hashCode();
  }
}

class ByIdentity {
  private final int a;

  @Override
  public boolean equals(Object other) {
    return this == other;
  }

  @Override
  public int hashCode() {
    return a;
  }
}
