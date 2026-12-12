class Escapes {
    String accent = "caf\u00e9";
    String escaped = "\\u0041";
    String newline = "\u0009".length() > 0 ? "x" : "y";
    char plain = 'A';

    // "\u0041"
    String text = "plain";
}
