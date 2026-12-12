import com.google.testing.junit.testparameterinjector.TestParameter;

class T {
    void f(@TestParameter boolean flag) {}

    void g(@TestParameter({"true"}) boolean flag) {}

    void h(@TestParameter({"true", "false"}) String text) {}

    // void f(@TestParameter({"true", "false"}) boolean flag) {}
    String s = "@TestParameter({\"true\", \"false\"}) boolean flag";
}
