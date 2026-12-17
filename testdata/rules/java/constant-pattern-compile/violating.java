import java.util.regex.Pattern;

class Rules {
    boolean matches(String input) {
        return Pattern.compile("a+").matcher(input).matches();
    }

    Pattern named() {
        Pattern p = Pattern.compile("[a-z]+", Pattern.CASE_INSENSITIVE);
        return p;
    }
}
