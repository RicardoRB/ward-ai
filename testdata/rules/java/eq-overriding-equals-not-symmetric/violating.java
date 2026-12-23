class Special extends Base {
  public boolean equals(Object other) {
    return other instanceof Special && super.equals(other);
  }
}

class Base {
  public boolean equals(Object other) {
    return other instanceof Base;
  }
}

class Parcel {
  public boolean equals(Object other) {
    return other != null && getClass() == other.getClass();
  }
}

class Envelope extends Parcel {
  public boolean equals(Object other) {
    return other instanceof Envelope || super.equals(other);
  }
}

class Satchel extends Parcel {
  private int size;

  public boolean equals(Object other) {
    return other instanceof Satchel that && that.size == size;
  }
}
