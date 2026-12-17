import java.util.concurrent.TimeUnit;

final class Waits {
  long same = TimeUnit.SECONDS.toSeconds(timeout());
  long small = TimeUnit.MILLISECONDS.toSeconds(5000);
  long days = TimeUnit.HOURS.toDays(48);
}
