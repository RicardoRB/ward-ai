import org.springframework.security.config.annotation.web.builders.HttpSecurity;

class Config {
  void kept(HttpSecurity http) throws Exception {
    http.headers().frameOptions().sameOrigin();
  }

  void lambda(HttpSecurity http) throws Exception {
    http.headers(headers -> headers.frameOptions(frame -> frame.deny()));
  }

  void other(HttpSecurity http) throws Exception {
    http.csrf().disable();
  }
}

final class QuotedFrames {
  // http.headers().frameOptions().disable();
  private String quoted = "http.headers().frameOptions().disable();";
}
