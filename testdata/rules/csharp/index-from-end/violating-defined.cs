#if NET8_0_OR_GREATER
#define NEWER
#else
#undef NEWER
#endif

public class Ends
{
    public int Last(int[] items)
    {
#if NEWER
        return items[items.Length - 1];
#else
        return 0;
#endif
    }
}
