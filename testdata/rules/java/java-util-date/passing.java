package demo;

import java.security.cert.X509Certificate;
import java.time.Instant;

final class Stamps {
  // new Date() is the old clock
  static final String TEXT = "new Date()";

  Instant now() {
    return Instant.now();
  }

  boolean current(X509Certificate certificate, Instant now) {
    return !now.isBefore(certificate.getNotBefore().toInstant())
        && now.isBefore(certificate.getNotAfter().toInstant());
  }

  Instant expiry(X509Certificate certificate) {
    return certificate.getNotAfter().toInstant().plusSeconds(60L);
  }

  long expiryMillis(X509Certificate certificate) {
    return certificate.getNotAfter().getTime();
  }
}

final class Borders {
  java.util.Date from(java.time.Instant at) {
    return java.util.Date.from(at);
  }

  java.time.Instant back(java.util.Date date) {
    return date.toInstant();
  }

  void handed(java.util.Calendar calendar, long at) {
    calendar.setTime(new java.util.Date(at));
    takes(new java.util.Date(at));
    new Holder(1, new java.util.Date(at));
    many("a", new java.util.Date(at), new java.util.Date(at));
  }

  java.time.Instant held(java.util.Calendar calendar, long at) {
    java.util.Date date = new java.util.Date(at);
    calendar.setTime(date);
    takes(date);
    return date.toInstant();
  }

  long cast(java.util.Map<String, Object> values) {
    return ((java.util.Date) values.get("at")).getTime();
  }

  long wrapped(java.security.cert.X509Certificate certificate) {
    return (certificate.getNotAfter()).getTime();
  }

  long local(java.security.cert.X509Certificate certificate) {
    java.util.Date expiry = certificate.getNotAfter();
    return expiry.getTime() + expiry.getTime();
  }

  static void takes(java.util.Date date) {}

  static void many(String name, java.util.Date... dates) {}

  static final class Holder {
    Holder(int id, java.util.Date date) {}
  }
}

final class Unresolved {
  void handed(Widget widget, long at) {
    widget.take(new java.util.Date(at));
    new Widget(new java.util.Date(at));
    java.util.Date date = new java.util.Date(at);
    widget.take(date);
    System.out.println(date);
  }

  void generated(Row row, Arguments made) {
    row.setAt(new java.util.Date());
    Row.builder().at(new java.util.Date());
    new Arguments(new java.util.Date());
  }

  long read(Widget widget) {
    java.util.Date at = widget.when();
    return widget.when().getTime() + at.getTime();
  }
}

@lombok.Data
class Row {
  private java.util.Date at;
}

@lombok.AllArgsConstructor
class Arguments {
  private java.util.Date at;
}

final class Declared {
  long parameter(java.util.Date date, java.util.Date other) {
    if (date.before(other) || date.after(other) || date.compareTo(other) == 0) {
      return new java.sql.Date(date.getTime()).toLocalDate().toEpochDay();
    }
    return (date).getTime();
  }

  boolean returned(java.util.Date other) {
    java.util.Date made = stamp();
    return made.before(other) && stamp().compareTo(other) > 0;
  }

  long listed(java.util.List<java.util.Date> dates, java.util.Date other) {
    java.util.Date first = dates.get(0);
    return first.compareTo(other);
  }

  java.util.Date stamp() {
    return null;
  }
}

final class Elements {
  void add(
      java.util.List<java.util.Date> list,
      ThreadLocal<java.util.Date> local,
      java.util.Map<String, java.util.Date> map,
      java.util.Map<java.util.Date, String> keys) {
    list.add(new java.util.Date());
    list.add(0, new java.util.Date());
    local.set(new java.util.Date());
    map.put("at", new java.util.Date());
    keys.put(new java.util.Date(), "at");
  }
}

class Chained extends Based {
  Chained() {
    this(new java.util.Date());
  }

  Chained(java.util.Date date) {
    super(new java.util.Date());
  }
}

class Based {
  Based(java.util.Date date) {}
}

final class Compared {
  boolean parameter(java.util.Date other) {
    java.util.Date now = new java.util.Date();
    return now.before(other) || now.after(other) || other.compareTo(now) > 0;
  }

  boolean inline(java.util.Date other) {
    return new java.util.Date().before(other) || other.after(new java.util.Date());
  }

  boolean result(Widget widget) {
    java.util.Date now = new java.util.Date();
    java.util.Date end = stamp();
    return now.before(end) && now.compareTo(widget.when()) > 0 && new java.util.Date().after(stamp());
  }

  java.util.Date stamp() {
    return null;
  }
}

final class Copied {
  void copy(java.util.Date day) {
    take((java.util.Date) day.clone());
    take(((java.util.Date) (day.clone())));
  }

  void take(java.util.Date day) {}
}

final class Made {
  void issue(Widget widget, java.util.Calendar calendar) {
    widget.expires(expiration());
    calendar.setTime(this.expiration());
  }

  private java.util.Date expiration() {
    return new java.util.Date(System.currentTimeMillis() + 60L);
  }
}
