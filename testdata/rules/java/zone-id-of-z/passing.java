import java.time.ZoneOffset;
import java.time.ZoneId;

final class Zones {
  ZoneId utc() {
    return ZoneOffset.UTC;
  }
}

final class QuotedJavaZoneIdOfZ {
  // return ZoneId.of("Z");
  private String quoted = "return ZoneId.of(\"Z\");";
}
