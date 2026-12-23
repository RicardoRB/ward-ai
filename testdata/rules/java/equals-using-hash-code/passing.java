package demo;

final class Point {
  // equals compares hashCode() values
  static final String TEXT = "hashCode() == other.hashCode()";

  int x;

  @Override
  public boolean equals(Object other) {
    return other instanceof Point point && point.x == x;
  }

  @Override
  public int hashCode() {
    return Integer.hashCode(x);
  }
}

final class Fast {
  private String name;

  private int id;

  @Override
  public boolean equals(Object obj) {
    if (this == obj) {
      return true;
    }
    if (obj == null || getClass() != obj.getClass()) {
      return false;
    }
    Fast other = (Fast) obj;
    if (hashCode() != other.hashCode()) {
      return false;
    }
    return name.equals(other.name) && id == other.id;
  }

  @Override
  public int hashCode() {
    return name.hashCode() + id;
  }
}

final class Cached {
  private int hash;

  private int id;

  @Override
  public boolean equals(Object obj) {
    if (!(obj instanceof Cached other)) {
      return false;
    }
    if (hash != 0 && hashCode() != other.hashCode()) return false;
    if (id != other.id) {
      return false;
    }
    return true;
  }

  @Override
  public int hashCode() {
    return id;
  }
}
