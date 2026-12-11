package demo;

import java.time.ZoneId;
import java.util.TimeZone;

final class Zones {
  TimeZone legacy() {
    return TimeZone.getTimeZone("EST");
  }

  ZoneId modern() {
    return ZoneId.of("PST");
  }
}
