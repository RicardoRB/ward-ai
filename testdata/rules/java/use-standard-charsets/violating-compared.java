final class Checks {
  byte[] bytes(String text) throws Exception {
    return text.getBytes("UTF-8");
  }

  String text(byte[] data) throws Exception {
    return new String(data, "ISO-8859-1");
  }

  String escape(String value) throws Exception {
    return URLEncoder.encode(value, "UTF-8");
  }
}
