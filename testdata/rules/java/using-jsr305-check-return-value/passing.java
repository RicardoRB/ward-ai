import com.google.errorprone.annotations.CheckReturnValue;
import javax.annotation.Nullable;

final class Api {
  @CheckReturnValue
  int value() {
    return 1;
  }

  @Nullable
  // import javax.annotation.CheckReturnValue;
  String text = "import javax.annotation.CheckReturnValue;";
}
