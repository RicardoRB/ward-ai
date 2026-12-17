import org.joda.time.convert.ConverterManager;
import org.joda.time.convert.DurationConverter;

final class Converters {
  void register(DurationConverter converter) {
    ConverterManager.getInstance().addDurationConverter(converter);
  }
}
