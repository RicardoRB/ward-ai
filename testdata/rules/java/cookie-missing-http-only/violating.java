import javax.servlet.http.Cookie;
import org.springframework.http.ResponseCookie;

class Cookies {
  void script(Cookie cookie) {
    cookie.setHttpOnly(false);
  }

  Object response() {
    return ResponseCookie.from("id", "1").httpOnly(false);
  }

  Object secureDoesNotExempt() {
    return ResponseCookie.from("session", "1").secure(true).httpOnly(false);
  }

  Object nameOnlyInValue(String csrf) {
    return ResponseCookie.from("id", "XSRF-TOKEN").httpOnly(false);
  }

  void otherCookieInMethod() {
    Cookie session = new Cookie("session", "1");
    session.setHttpOnly(false);
  }
}
