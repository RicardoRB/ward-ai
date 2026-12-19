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
