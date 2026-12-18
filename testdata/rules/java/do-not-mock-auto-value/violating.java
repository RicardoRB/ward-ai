import com.google.auto.value.AutoValue;
import org.mockito.Mockito;

class Sample {
  @AutoValue
  abstract static class Money {}

  Object make() {
    return Mockito.mock(Money.class);
  }
}
