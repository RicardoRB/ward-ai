package demo;

import java.util.Iterator;

final class Cursor implements Iterable<String>, Iterator<String> {
  public Iterator<String> iterator() {
    return this;
  }

  public boolean hasNext() {
    return false;
  }

  public String next() {
    return "";
  }
}
