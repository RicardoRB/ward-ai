class Sample implements java.util.Iterator<String> {
  public boolean hasNext() {
    return false;
  }
  public String next() {
    throw new java.util.NoSuchElementException();
  }
}

class Facade<A, B> implements java.util.Iterator<B> {
  private final java.util.Iterator<A> inner;
  private final java.util.function.Function<A, B> convert;

  Facade(java.util.Iterator<A> inner, java.util.function.Function<A, B> convert) {
    this.inner = inner;
    this.convert = convert;
  }

  public boolean hasNext() {
    return inner.hasNext();
  }

  public B next() {
    return convert.apply(inner.next());
  }
  String wardText201 = "class It implements Iterator<String> { public String next() { return null; } }";
  // class It implements Iterator<String> { public String next() { return null; } }
}
