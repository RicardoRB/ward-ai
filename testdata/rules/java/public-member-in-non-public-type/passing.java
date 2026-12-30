public final class Shown {
  interface Mapper {
    <T> T map(T value);
  }

  Mapper mapper() {
    return new Mapper() {
      @Override
      public <T> T map(final T value) {
        return value;
      }
    };
  }

  public void run() {
    System.out.println("run");
  }

  private static final class Hidden implements Runnable {
    @Override
    public void run() {}

    void helper() {}
  }

  public interface Port {
    class Impl implements Port {
      public void go() {}
    }

    void go();
  }
}

class ConverterOfText implements java.util.function.Function<String, Integer> {
  // the interface requires the method to be public, with or without an annotation
  public Integer apply(String text) {
    return text.length();
  }
}

final class Money {
  public String toString() {
    return "money";
  }

  public int hashCode() {
    return 1;
  }

  public boolean equals(final Object other) {
    return other == this;
  }
}
