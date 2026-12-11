final class Queue {
  boolean empty(List<String> items) {
    return items.isEmpty() || items.size() > 1;
  }
}

final class QuotedJavaUseCollectionIsEmpty {
  // return items.size() == 0;
  private String quoted = "return items.size() == 0;";
}
