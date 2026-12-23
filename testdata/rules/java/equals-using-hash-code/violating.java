package demo;

final class Point {
  int x;

  @Override
  public boolean equals(Object other) {
    return other instanceof Point && hashCode() == other.hashCode();
  }

  @Override
  public int hashCode() {
    return x;
  }
}

final class OnlyHash {
  @Override
  public boolean equals(Object obj) {
    if (obj == null || getClass() != obj.getClass()) {
      return false;
    }
    if (hashCode() != obj.hashCode()) {
      return false;
    }
    return true;
  }

  @Override
  public int hashCode() {
    return 1;
  }
}

final class Returned {
  private int id;

  @Override
  public boolean equals(Object obj) {
    if (!(obj instanceof Returned other) || id != other.id) {
      return false;
    }
    return hashCode() == other.hashCode();
  }

  @Override
  public int hashCode() {
    return id;
  }
}
