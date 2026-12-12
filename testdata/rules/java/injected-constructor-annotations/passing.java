import com.google.inject.Inject;
import com.google.inject.name.Named;

class T {
    @Inject
    T(@Named("x") String a) {}

    @Inject(optional = true)
    String field;

    @Inject(optional = true)
    void setIt(String v) {}
}

class U {
    @Named("x")
    String text;

    @Named("x")
    U(int a) {}

    // @Inject(optional = true) T(String a) {}
    String s = "@Inject(optional = true) T(String a)";
}
