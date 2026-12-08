class Sample implements java.util.Iterator<String> {
  public boolean hasNext() {
    return false;
  }
  public String next() {
    return null;
  }
}

class Bad implements java.util.Iterator<String> {
  private int i;

  public boolean hasNext() {
    return i < 3;
  }

  public String next() {
    return "v" + i++;
  }
}
