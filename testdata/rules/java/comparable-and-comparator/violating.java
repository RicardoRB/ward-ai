package demo;

import java.util.Comparator;

final class Both implements Comparable<Both>, Comparator<Both> {
  public int compareTo(Both other) {
    return 0;
  }

  public int compare(Both left, Both right) {
    return 0;
  }
}
