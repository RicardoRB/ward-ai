import javax.servlet.http.Cookie;
import org.springframework.http.ResponseCookie;

class Cookies {
  void harden(Cookie cookie) {
    cookie.setHttpOnly(true);
    cookie.setSecure(false);
  }

  Object response() {
    return ResponseCookie.from("id", "1").httpOnly(true).secure(false);
  }

  Object antiCsrf(String token) {
    return ResponseCookie.from("XSRF-TOKEN", token)
        .path("/").secure(true).httpOnly(false).sameSite("Lax").build();
  }

  void antiCsrfCookie(String token, javax.servlet.http.HttpServletResponse response) {
    Cookie cookie = new Cookie("XSRF-TOKEN", token);
    cookie.setHttpOnly(false);
    cookie.setSecure(true);
    response.addCookie(cookie);
  }
  String wardText193 = "cookie.setHttpOnly(false)";
  // cookie.setHttpOnly(false);
}
