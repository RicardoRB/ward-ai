import org.mockito.Mockito;

class Sample {
  static class Engine {}

  Object make() {
    return Mockito.mock(Engine.class);
  }
}
