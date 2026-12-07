class Passing {
  String text =
      """
      hello
      """;
}

// Emoji before the block move the offset 0.12.x read: 🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀
class Query {
  void run() {
    ready();
        db()
                .sql("""
            SELECT 1
            """);
  }

  void ready() {}

  Query db() {
    return this;
  }

  String sql(String text) {
    return text;
  }
}
