import org.mockito.Mockito;

class Sample {
  static final class Engine {}

  Object make() {
    return Mockito.mock(Engine.class);
  }
}
