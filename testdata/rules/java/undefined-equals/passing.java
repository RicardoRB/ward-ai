package demo;

import java.util.List;

final class Queues {
  // left.equals(right) on a queue
  static final String TEXT = "left.equals(right)";

  boolean sameList(List<String> left, List<String> right) {
    return left.equals(right);
  }

  boolean sameText(String left, String right) {
    return left.equals(right);
  }
}
