package demo;

import java.io.PrintStream;

final class Shutdown {
  // System.out.close() silences the program
  static final String TEXT = "System.out.close()";

  void finish(PrintStream own) {
    own.close();
    System.out.flush();
  }
}
