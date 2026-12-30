class Copy {
  Copy clone() {
    return new Copy();
  }
}

class Unsettled { // hit
  public Object clone() throws CloneNotSupportedException {
    throw new CloneNotSupportedException();
  }
}

class Declines { // hit
  public final Object clone() {
    throw new UnsupportedOperationException();
  }
}
