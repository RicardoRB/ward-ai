
import org.joda.time.Duration;

final class Converters {
  // ConverterManager.getInstance() is only a comment
  String text = "ConverterManager.getInstance()";

  Duration convert(long millis) {
    return Duration.millis(millis);
  }
}
