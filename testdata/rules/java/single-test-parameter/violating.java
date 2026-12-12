import com.google.testing.junit.testparameterinjector.TestParameters;

class T {
    @TestParameters("{count: 1}")
    @TestParameters("{count: 2}")
    void f(int count) {}
}
