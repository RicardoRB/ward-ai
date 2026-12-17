package fixture

fun f(http: HttpSecurity) {
    http.csrf { it.csrfTokenRepository(repo) }
    http.csrf(Customizer.withDefaults())
    http.csrf().ignoringRequestMatchers("/api")
    http.cors().disable()
    // http.csrf().disable()
    val text = "http.csrf().disable()"
}
