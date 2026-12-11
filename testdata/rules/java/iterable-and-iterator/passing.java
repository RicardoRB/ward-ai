package demo;

import java.util.Iterator;

// class Cursor implements Iterable<String>, Iterator<String>
final class Items implements Iterable<String> {
  static final String TEXT = "implements Iterable<String>, Iterator<String>";

  public Iterator<String> iterator() {
    return java.util.List.<String>of().iterator();
  }
}

final class Walk implements Iterator<String> {
  public boolean hasNext() {
    return false;
  }

  public String next() {
    return "";
  }
}
