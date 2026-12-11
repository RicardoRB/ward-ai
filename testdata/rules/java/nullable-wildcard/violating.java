import java.util.List;
import org.jspecify.annotations.Nullable;

class Wild {
  List<@Nullable ?> any;
  List<@Nullable ? extends Number> numbers;
}
