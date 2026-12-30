final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    Object x = DateTimeFormatter.ofPattern("YYYY-MM-dd");
  }
}

final class Quoted {
  Object a = DateTimeFormatter.ofPattern("'w' YYYY"); // hit DateTimeFormatter
  Object b = new SimpleDateFormat("YYYY 'week'"); // hit new
}
