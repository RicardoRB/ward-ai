#if UNKNOWN_SWITCH
#define OLDER
#endif

public class Ends
{
    public int Last(int[] items)
    {
#if !OLDER
        return items[items.Length - 1];
#else
        return items[items.Length - 2];
#endif
    }
}
