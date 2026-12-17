import org.springframework.security.config.annotation.web.builders.HttpSecurity;

class Config {
  void chained(HttpSecurity http) throws Exception {
    http.headers().frameOptions().disable();
  }

  void lambda(HttpSecurity http) throws Exception {
    http.headers(headers -> headers.frameOptions(frame -> frame.disable()));
  }

  void reference(HttpSecurity http) throws Exception {
    http.headers(headers -> headers.frameOptions(FrameOptionsConfig::disable));
  }
}
