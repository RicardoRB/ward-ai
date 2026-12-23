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

class Hamper extends Parcel {
  private int size;

  public boolean equals(Object other) {
    if (other instanceof Hamper that && that.size == size) return true;
    return other instanceof Hamper && super.equals(other);
  }
}

class Trunk extends Parcel {
  private boolean sealed;

  public boolean equals(Object other) {
    if (sealed) {
      if (!super.equals(other)) return false;
    }
    return other instanceof Trunk;
  }
}
