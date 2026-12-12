import java.util.concurrent.TimeUnit;

final class Waits {
  long a = TimeUnit.SECONDS.toMillis(5);
  long b = TimeUnit.MILLISECONDS.toSeconds(elapsed());
  long c = TimeUnit.DAYS.toHours(2);
  // long d = TimeUnit.SECONDS.toSeconds(timeout());
  String text = "TimeUnit.SECONDS.toSeconds(timeout())";
}
