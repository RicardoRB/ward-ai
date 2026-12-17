import org.robolectric.shadow.api.Shadow;

class T {
    void run(Object a) {
        // Shadow.directlyOn(a, Object.class);
        String s = "Shadow.directlyOn(a, Object.class)";
        Shadow.extract(a);
        directlyOn(a, Object.class);
    }
}
