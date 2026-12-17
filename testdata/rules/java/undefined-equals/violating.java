package demo;

import java.util.Queue;

final class Queues {
  boolean same(Queue<String> left, Queue<String> right) {
    return left.equals(right);
  }

  boolean sameText(CharSequence left, CharSequence right) {
    return left.equals(right);
  }
}
