import org.mockito.Mock;

class T {
    @Mock Foo foo;

    @Mock private Bar bar;

    // @Mock Foo other = mock(Foo.class);
    String s = "@Mock Foo other = mock(Foo.class);";

    @Spy Foo spy = new Foo();

    Foo plain = new Foo();
}
