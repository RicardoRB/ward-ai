public class Sample
{
    public void Run(int[] items)
    {
#if NETCOREAPP3_0_OR_GREATER
        var a = items[items.Length - 1];
#else
        var a = items[items.Length - 1];
#endif
        var a = items[items.Length - 1];
    }
}
