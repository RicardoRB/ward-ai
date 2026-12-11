package demo;

import java.time.ZoneId;
import java.util.TimeZone;

final class Zones {
  // TimeZone.getTimeZone("EST") is ambiguous
  static final String TEXT = "TimeZone.getTimeZone(\"EST\")";

  TimeZone legacy() {
    return TimeZone.getTimeZone("America/New_York");
  }

  ZoneId modern() {
    return ZoneId.of("UTC");
  }
}
