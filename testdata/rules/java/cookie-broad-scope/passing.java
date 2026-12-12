import javax.servlet.http.Cookie;

class Cookies {
  void narrow(Cookie cookie) {
    cookie.setDomain("app.example.com");
  }

  void chosen(Cookie cookie, String host) {
    cookie.setDomain(host);
  }
}

final class QuotedDomain {
  // cookie.setDomain(".example.com");
  private String quoted = "cookie.setDomain(\".example.com\");";
}
