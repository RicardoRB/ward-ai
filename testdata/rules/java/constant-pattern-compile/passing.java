import java.util.regex.Pattern;

class Rules {
    private static final Pattern WORD = Pattern.compile("[a-z]+");
    private final Pattern field = Pattern.compile("x+");

    boolean matches(String input, String regex) {
        return Pattern.compile(regex).matcher(input).matches();
    }

    boolean loop(String[] inputs) {
        for (String input : inputs) {
            if (Pattern.compile("a+").matcher(input).matches()) {
                return true;
            }
        }
        return false;
    }

    String text() {
        // Pattern.compile("a+")
        return "Pattern.compile(\"a+\")";
    }
}
