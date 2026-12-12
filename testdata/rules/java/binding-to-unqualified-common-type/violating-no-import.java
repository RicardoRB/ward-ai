class Wiring {
  void configure() {
    bind(String.class).toInstance("value");
  }
}
