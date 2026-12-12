import com.google.errorprone.annotations.CheckReturnValue;

class T {
    // import javax.annotation.CheckReturnValue;
    String s = "import javax.annotation.CheckReturnValue;";

    @CheckReturnValue
    int f() {
        return 1;
    }

    @javax.annotation.Nullable
    String g() {
        return null;
    }
}
