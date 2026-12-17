import org.robolectric.shadow.api.Shadow;

class T {
    void run(Object a) {
        Shadow.directlyOn(a, Object.class).toString();
    }
}
