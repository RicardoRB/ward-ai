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
