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

final class Narrowed {
  boolean inCondition(CharSequence left, CharSequence right) {
    if (left instanceof String && right instanceof String) {
      return left.equals(right);
    }
    return false;
  }

  boolean inSameExpression(CharSequence left, CharSequence right) {
    return left instanceof String && right instanceof String && left.equals(right);
  }

  boolean inTernary(CharSequence left, CharSequence right) {
    return (left instanceof String && right instanceof String) ? left.equals(right) : false;
  }

  boolean afterEarlyExit(CharSequence left, CharSequence right) {
    if (!(left instanceof String) || !(right instanceof String)) {
      return false;
    }
    return left.equals(right);
  }

  boolean withString(CharSequence left, String right) {
    if (!(left instanceof String)) throw new IllegalArgumentException();
    return left.equals(right);
  }
}
