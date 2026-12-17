import org.mockito.Mock;

class T {
    @Mock Foo foo = mock(Foo.class);

    @Mock
    private Bar bar = null;
}
