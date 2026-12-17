package demo;

import java.util.Comparator;

// class Both implements Comparable<Both>, Comparator<Both>
final class Ordered implements Comparable<Ordered> {
  static final String TEXT = "implements Comparable<Both>, Comparator<Both>";

  public int compareTo(Ordered other) {
    return 0;
  }
}

final class ByLength implements Comparator<String> {
  public int compare(String left, String right) {
    return left.length() - right.length();
  }
}
