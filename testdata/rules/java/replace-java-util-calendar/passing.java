class Clock {
  Object now() {
    return java.time.Instant.now();
  }
}

final class QuotedJavaReplaceJavaUtilCalendar {
  // return Calendar.getInstance();
  private String quoted = "return Calendar.getInstance();";
}
