import java.io.Console;

class Passing {
  String read() {
    Console console = System.console();
    return console.readLine();
  }

  boolean other(Object value) {
    return value != null;
  }

  // return System.console() != null;
  String note = "return System.console() != null;";
}
