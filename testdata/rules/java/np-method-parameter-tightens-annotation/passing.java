import org.jspecify.annotations.Nullable;
import javax.annotation.CheckForNull;

class Base {
  void accept(@CheckForNull java.util.List<String> texts) {}
}

class Child extends Base {
  void accept(@CheckForNull java.util.List<@Nullable String> texts) {}
}

