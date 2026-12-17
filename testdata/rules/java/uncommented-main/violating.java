class Violating {
  public static void main(String[] args) {
  }

  static class Nested {
    public static void main(final String... arguments) {
    }
  }
}

@SpringBootApplication
class Application {
}

class Second {
  public static void main(String[] args) {
    System.out.println(args.length);
  }
}
