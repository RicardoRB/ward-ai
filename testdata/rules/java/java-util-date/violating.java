package demo;

import java.security.cert.X509Certificate;
import java.util.Date;

final class Stamps {
  void touch() {
    Date made = new Date(0L);
    made.setTime(1L);
  }

  void moved(X509Certificate certificate) {
    certificate.getNotAfter().setTime(3L);
  }

  void kept(X509Certificate certificate) {
    Date expiry = certificate.getNotAfter();
    expiry.setTime(2L);
  }
}

final class Borders {
  private final java.util.Date started = new java.util.Date();

  void handed(long at) {
    takes(new java.util.Date(at));
    many("a", new java.util.Date(at));
    any(new java.util.Date(at));
  }

  void changed(long at) {
    java.util.Date date = new java.util.Date(at);
    takes(date);
    date.setTime(at);
  }

  java.util.Date made() {
    return new java.util.Date();
  }

  int year(java.security.cert.X509Certificate certificate) {
    return certificate.getNotAfter().getYear();
  }

  long moved(java.util.Map<String, Object> values) {
    java.util.Date date = (java.util.Date) values.get("at");
    date.setTime(1L);
    return date.getTime();
  }

  static <T> void any(T value) {}

  static void takes(java.util.Date date) {}

  static void many(String name, Object... dates) {}
}

final class Declared {
  void changes(java.util.Date date) {
    date.setTime(1L);
    date.setHours(date.getYear());
  }

  long replaced(java.util.Date date) {
    date = new java.util.Date(0L);
    return date.getTime();
  }

  void sorted(Comparable<java.util.Date> first) {
    keep(new java.util.Date());
  }

  long clock() {
    return (new java.util.Date()).getTime();
  }

  long held() {
    java.util.Date now = new java.util.Date();
    return now.getTime();
  }

  boolean early(java.util.Date other) {
    java.util.Date now = new java.util.Date();
    return now.before(new java.util.Date(0L));
  }

  static void keep(Comparable<java.util.Date> value) {}
}

final class Elements {
  void add(
      java.util.List<Object> list,
      ThreadLocal<Object> local,
      java.util.Map<String, Object> map,
      java.util.Map<java.util.Date, String> dates,
      java.util.List<java.util.Date> found) {
    list.add(new java.util.Date());
    local.set(new java.util.Date());
    map.put("at", new java.util.Date());
    dates.containsKey(new java.util.Date());
    found.contains(new java.util.Date());
  }
}

class Chained extends Based {
  Chained() {
    this(new java.util.Date());
  }

  Chained(Object value) {
    super(new java.util.Date());
  }
}

class Based {
  Based(Object value) {}
}

final class Compared {
  private java.util.Date end;

  boolean both() {
    java.util.Date first = new java.util.Date();
    java.util.Date second = new java.util.Date(0L);
    return first.before(second);
  }

  boolean inline() {
    return new java.util.Date().before(new java.util.Date(0L));
  }

  boolean field() {
    java.util.Date now = new java.util.Date();
    return now.before(end);
  }

  long read(java.util.Date other) {
    java.util.Date now = new java.util.Date();
    boolean early = now.before(other);
    return now.getTime();
  }

  void changed(java.util.Date other) {
    java.util.Date now = new java.util.Date();
    boolean late = now.after(other);
    now.setTime(1L);
  }
}

final class Copied {
  Object kept;

  void copy(java.util.Date day) {
    any(day.clone());
    any((java.util.Date) day.clone());
    kept = day.clone();
  }

  void any(Object value) {}
}

final class Made {
  void issue(java.util.Calendar calendar) {
    calendar.setTime(open());
    calendar.setTime(shared());
    long at = shared().getTime();
  }

  java.util.Date open() {
    return new java.util.Date();
  }

  private java.util.Date shared() {
    return new java.util.Date();
  }

  private java.util.Date unused() {
    return new java.util.Date();
  }
}
