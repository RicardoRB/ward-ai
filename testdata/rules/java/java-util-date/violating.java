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
