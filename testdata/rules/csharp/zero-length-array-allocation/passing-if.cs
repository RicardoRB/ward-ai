public class Sample
{
    public void Run()
    {
#if NET46_OR_GREATER || NETSTANDARD
        System.Console.WriteLine();
#else
        var a = new byte[0];
#endif
    }
}
