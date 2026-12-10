import javax.servlet.http.Cookie;
import javax.servlet.http.HttpServletResponse;

class Cookies {
  void session(HttpServletResponse response) {
    Cookie cookie = new Cookie("id", "1");
    cookie.setSecure(true);
    response.addCookie(cookie);
  }

  void other(HttpServletResponse response, Cookie first, Cookie second) {
    first.setSecure(true);
    response.addCookie(first);
  }

  void computed(HttpServletResponse response, boolean tls) {
    Cookie flagged = new Cookie("id", "1");
    flagged.setSecure(tls);
    response.addCookie(flagged);
  }

  void builtElsewhere(HttpServletResponse response, Cookie fromElsewhere) {
    response.addCookie(fromElsewhere);
  }

  void wrapped(Wrapper wrapper) {
    Cookie cookie = new Cookie("id", "1");
    wrapper.addCookie(cookie);
  }
}
