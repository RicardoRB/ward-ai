import org.springframework.http.ResponseCookie;

class Cookies {
  Object plain() {
    return ResponseCookie.from("session", "value").httpOnly(true).secure(true).build();
  }

  Object bare() {
    return ResponseCookie.from("session", "value").build();
  }
}
