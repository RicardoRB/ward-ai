import com.google.inject.Inject;
import com.google.inject.name.Named;

class T {
    @Inject(optional = true)
    T(String a) {}
}

class U {
    @Inject
    @Named("x")
    U(String a) {}
}
