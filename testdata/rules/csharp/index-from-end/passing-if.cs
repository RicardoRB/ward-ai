public class Sample
{
    public void Run(int[] items)
    {
#if NETCOREAPP3_0_OR_GREATER
        System.Console.WriteLine();
#else
        var a = items[items.Length - 1];
#endif
    }
}
