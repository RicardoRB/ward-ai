package demo;

final class Account {
  // Account(String userID)
  static final String TEXT = "Account(String userID)";

  private final String userId;

  Account(String userId) {
    this.userId = userId;
  }

  void rename(String id) {}
}

final class Limits {
  private static final int LIMIT = 10;

  boolean within(int limit) {
    return limit < LIMIT;
  }
}
