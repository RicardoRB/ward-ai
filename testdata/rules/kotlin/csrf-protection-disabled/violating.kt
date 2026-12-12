package fixture

fun f(http: HttpSecurity) {
    http.csrf().disable()
    http.csrf { it.disable() }
    http.csrf { disable() }
    http.csrf(AbstractHttpConfigurer::disable)
}
