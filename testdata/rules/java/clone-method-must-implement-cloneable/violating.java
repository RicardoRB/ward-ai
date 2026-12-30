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
