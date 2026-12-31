final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    Object x = DateTimeFormatter.ofPattern("yyyy-MM-dd");
    Object y = new SimpleDateFormat("YYYY-ww");
  }
}

final class QuotedJavaMisusedWeekYear {
  // Object x = DateTimeFormatter.ofPattern("YYYY-MM-dd");
  private String quoted = "Object x = DateTimeFormatter.ofPattern(\"YYYY-MM-dd\");";
}

final class Quoted {
  Object a = DateTimeFormatter.ofPattern("'YYYY' yyyy");
  Object b = DateTimeFormatter.ofPattern("yyyy-'Y'MM");
  Object c = new SimpleDateFormat("'Year' yyyy");
}
