import javax.servlet.http.Cookie;
import org.springframework.http.ResponseCookie;

class Cookies {
  void secure(Cookie cookie) {
    cookie.setSecure(false);
  }

  Object response() {
    return ResponseCookie.from("id", "1").secure(false);
  }

  Object csrfNotExempt() {
    return ResponseCookie.from("XSRF-TOKEN", "1").secure(false);
  }
}
