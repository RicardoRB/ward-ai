class Passing {
  public static void main(int count) {
  }

  void main(String[] args) {
  }

  public static int main(int more, String... args) {
    return 0;
  }

  static void run(String... args) {
  }
}

@SpringBootApplication
class Application {
  public static void main(String[] args) {
    start(args);
  }

  static void start(String... args) {}
}

class Launcher {
  public static void main(String[] args) {
    SpringApplication.run(Launcher.class, args);
  }
}

class Builder {
  public static void main(String... args) {
    new SpringApplicationBuilder(Builder.class).profiles("test").run(args);
  }
}
