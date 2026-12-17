package demo;

import java.io.PrintStream;

final class Report {
  // System.out.println(line) is not logging
  static final String TEXT = "System.out.println(line)";

  void show(PrintStream sink, String line) {
    sink.println(line);
  }
}
