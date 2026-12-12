import javax.annotation.CheckReturnValue;

class T {
    @CheckReturnValue
    int f() {
        return 1;
    }

    @javax.annotation.CheckReturnValue
    int g() {
        return 2;
    }
}
