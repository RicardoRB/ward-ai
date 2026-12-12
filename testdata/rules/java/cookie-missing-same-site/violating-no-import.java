class Cookies {
  Object plain() {
    return ResponseCookie.from("session", "value").build();
  }
}
