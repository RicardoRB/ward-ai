public class Sample
{
    public void Run()
    {
#if NET46_OR_GREATER || NETSTANDARD
        var a = new byte[0];
#else
        var a = new byte[0];
#endif
        var a = new byte[0];
    }
}
