import java.text.SimpleDateFormat;
class Dates {
  private static final SimpleDateFormat FORMAT = new SimpleDateFormat("yyyy");
}

final class Partly {
  private static final java.text.SimpleDateFormat HALF = new java.text.SimpleDateFormat("yyyy");
  private static final java.text.SimpleDateFormat MIXED = new java.text.SimpleDateFormat("yyyy");
  private static final java.text.SimpleDateFormat ESCAPED = new java.text.SimpleDateFormat("yyyy");
  private static final java.text.SimpleDateFormat DEFERRED = new java.text.SimpleDateFormat("yyyy");
  static final java.text.SimpleDateFormat SHARED = new java.text.SimpleDateFormat("yyyy");

  String half(java.util.Date date) {
    synchronized (HALF) {
      HALF.format(date);
    }
    return HALF.format(date);
  }

  static synchronized String mixed(java.util.Date date) {
    return MIXED.format(date);
  }

  String other(java.util.Date date) {
    synchronized (MIXED) {
      return MIXED.format(date);
    }
  }

  java.text.SimpleDateFormat escaped() {
    synchronized (ESCAPED) {
      return ESCAPED;
    }
  }

  Runnable deferred(java.util.Date date) {
    synchronized (DEFERRED) {
      return () -> DEFERRED.format(date);
    }
  }

  String shared(java.util.Date date) {
    synchronized (SHARED) {
      return SHARED.format(date);
    }
  }
}

final class OtherLock {
  private static final java.text.SimpleDateFormat FORMAT = new java.text.SimpleDateFormat("yyyy"); // hit

  String format(java.util.Date date, Partly other) {
    synchronized (other.FORMAT) {
      return FORMAT.format(date);
    }
  }
}

final class HandedOn {
  private static final java.text.SimpleDateFormat FORMAT = new java.text.SimpleDateFormat("yyyy"); // hit

  String format(java.util.Date date) {
    synchronized (FORMAT) {
      return FORMAT.format(date);
    }
  }

  java.util.function.Function<java.util.Date, String> later() {
    return FORMAT::format;
  }
}
