import java.util.List;
import org.jspecify.annotations.Nullable;

class Wild {
  List<? extends @Nullable Number> numbers;
  List<@Nullable String> names;
  List<?> any;
  // List<@Nullable ?> in a comment
  String text = "List<@Nullable ?>";
}
