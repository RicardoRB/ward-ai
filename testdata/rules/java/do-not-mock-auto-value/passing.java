import com.google.auto.value.AutoValue;
import org.mockito.Mockito;

class Sample {
  @AutoValue
  abstract static class Money {}

  interface Service {}

  Object make() {
    return Mockito.mock(Service.class);
  }
}
