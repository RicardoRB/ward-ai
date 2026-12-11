final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    Object x = new SimpleDateFormat("yyyy-MM-dd");
    Object y = new SimpleDateFormat("yyyy-DDD");
  }
}

final class QuotedJavaMisusedDayOfYear {
  // Object x = new SimpleDateFormat("yyyy-MM-DD");
  private String quoted = "Object x = new SimpleDateFormat(\"yyyy-MM-DD\");";
}
