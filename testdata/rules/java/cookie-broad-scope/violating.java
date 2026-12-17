import javax.servlet.http.Cookie;

class Cookies {
  void shared(Cookie cookie) {
    cookie.setDomain(".example.com");
  }

  Object spring(org.springframework.http.ResponseCookie.ResponseCookieBuilder builder) {
    return builder.domain(".example.com");
  }
}
