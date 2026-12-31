class Point {
  int x;

  @Override
  public boolean equals(Object o) {
    if (this == o) {
      return true;
    }
    if (getClass() != o.getClass()) {
      return false;
    }
    return x == ((Point) o).x;
  }

  @Override
  public int hashCode() {
    return x;
  }
}

class ChecksAnotherValue {
  private Object id;

  @Override
  public boolean equals(Object o) { // BAD
    if (Objects.isNull(this.id)) {
      return false;
    }
    return getClass() == o.getClass();
  }
}

class OwnIsNull {
  @Override
  public boolean equals(Object o) { // BAD
    if (Strings.isNull(o)) {
      return false;
    }
    return getClass() == o.getClass();
  }
}

class OwnStaticIsNull {
  static boolean isNull(Object o) {
    return false;
  }

  @Override
  public boolean equals(Object o) { // BAD
    if (isNull(o)) {
      return false;
    }
    return getClass() == o.getClass();
  }
}
