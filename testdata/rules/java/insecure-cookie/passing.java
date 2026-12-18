import javax.servlet.http.Cookie;
import org.springframework.http.ResponseCookie;

class Cookies {
  void harden(Cookie cookie) {
    cookie.setSecure(true);
    cookie.setHttpOnly(false);
  }

  Object response() {
    return ResponseCookie.from("id", "1").secure(true).httpOnly(false);
  }
  String wardText193 = "cookie.setSecure(false)";
  // cookie.setSecure(false);
}
