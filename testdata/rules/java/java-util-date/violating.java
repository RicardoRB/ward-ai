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
