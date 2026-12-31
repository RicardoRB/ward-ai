import java.util.function.Function;

class Violating {
  void run() {
    Runnable r = () -> go();
    Function<String, Integer> f = s -> s.length();
  }
  void go() {
  }
}

class Kept {
  private StringBuilder sb;
  private String other;

  Kept() {
    sb = new StringBuilder();
  }

  void reset() {
    other = "";
  }

  void use() {
    Function<String, StringBuilder> append = x -> sb.append(x);
    Runnable reverse = () -> this.sb.reverse();
    Runnable chained = () -> sb.reverse().toString();
  }
}

class Unrelated {
  private final StringBuilder sb = new StringBuilder();
  private StringBuilder moved = new StringBuilder();

  void other() {
    String sb;
    sb = "x";
  }

  void reset() {
    moved = new StringBuilder();
  }

  void use(StringBuilder moved) {
    Function<String, StringBuilder> append = x -> sb.append(x); // hit
    Function<String, StringBuilder> given = x -> moved.append(x); // hit
  }
}
