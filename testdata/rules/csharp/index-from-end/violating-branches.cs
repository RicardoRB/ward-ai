#define LOCAL_FLAG
public class Sample
{
    public int Run(int[] items)
    {
#if NETFRAMEWORK
        var a = items[items.Length - 1];
#elif NETCOREAPP3_0_OR_GREATER
        var b = items[items.Length - 1];
#else
        var c = items[items.Length - 1];
#endif
#if !NETFRAMEWORK
#if DEBUG
        var d = items[items.Length - 1];
#endif
        var e = items[items.Length - 1];
#endif
#if LOCAL_FLAG && NET8_0
        var f = items[items.Length - 1];
#endif
#if NET || LEGACY
        var g = items[items.Length - 1];
#endif
#if NET && LEGACY
        var h = items[items.Length - 1];
#endif
        return 0;
    }
}
