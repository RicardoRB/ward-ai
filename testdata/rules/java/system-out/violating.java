package demo;

final class Report {
  void show(String line) {
    System.out.println(line);
    System.err.printf("%s%n", line);
  }
}
