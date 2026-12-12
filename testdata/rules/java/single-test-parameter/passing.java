import com.google.testing.junit.testparameterinjector.TestParameters;

class T {
    @TestParameters("{count: 1, name: a}")
    void f(int count, String name) {}

    @TestParameter
    void g(int count) {}

    void h(int count) {}

    // @TestParameters("{count: 1}") void f(int count) {}
    String s = "@TestParameters(\"{count: 1}\")";
}
