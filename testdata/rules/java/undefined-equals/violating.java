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

final class NotNarrowed {
  boolean onlyReceiver(CharSequence left, CharSequence right) {
    return left instanceof String && left.equals(right);
  }

  boolean builders(Object left, Object right) {
    if (left instanceof StringBuilder && right instanceof StringBuilder) {
      return ((StringBuilder) left).equals(right);
    }
    return false;
  }

  boolean afterTheIf(CharSequence left, CharSequence right) {
    if (left instanceof String && right instanceof String) {
      return true;
    }
    return left.equals(right);
  }

  boolean reassigned(CharSequence left, CharSequence right) {
    if (left instanceof String && right instanceof String) {
      left = new StringBuilder(left);
      return left.equals(right);
    }
    return false;
  }

  boolean eitherOne(CharSequence left, CharSequence right) {
    if (left instanceof String || right instanceof String) {
      return left.equals(right);
    }
    return false;
  }
}
