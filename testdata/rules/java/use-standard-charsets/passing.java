import java.nio.charset.StandardCharsets;

final class Codec {
  Charset utf8 = StandardCharsets.UTF_8;
}

final class QuotedJavaUseStandardCharsets {
  // Charset utf8 = Charset.forName("UTF-8");
  private String quoted = "Charset utf8 = Charset.forName(\"UTF-8\");";
}
