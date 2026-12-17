final class Checks {
  void verify(Page page, Response response) {
    assertEquals("UTF-8", response.charset());
    assertEquals("ISO-8859-1", page.encodingOf("text/html"));
    assertTrue(page.title().contains("UTF-16BE"));
    assertEquals("UTF-8", page.settings().charset().name());
    assertEquals("UTF-8", declaration.attr("encoding"));
  }
}
