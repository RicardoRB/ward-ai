class Config {
  private static Config instance;

  Config getInstance() {
    if (instance == null) {
      instance = new Config();
    }
    return instance;
  }
}

final class QuotedJavaSingletonClassReturningNewInstance {
  // Config getInstance() {
  private String quoted = "Config getInstance() {";
}
