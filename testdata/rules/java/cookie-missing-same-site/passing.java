import org.springframework.http.ResponseCookie;

class Cookies {
  Object strict() {
    return ResponseCookie.from("session", "value").sameSite("Strict").build();
  }

  Object lax() {
    return ResponseCookie.from("session", "value").secure(true).sameSite("Lax").build();
  }
}

final class QuotedCookie {
  // ResponseCookie.from("session", "value").build();
  private String quoted = "ResponseCookie.from(\"session\", \"value\").build();";
}
