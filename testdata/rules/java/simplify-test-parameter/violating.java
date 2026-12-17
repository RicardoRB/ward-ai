import com.google.testing.junit.testparameterinjector.TestParameter;

class T {
    void f(@TestParameter({"true", "false"}) boolean flag) {}

    void g(@TestParameter({"false", "true"}) Boolean flag) {}
}
