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
