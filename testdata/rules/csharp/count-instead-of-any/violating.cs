using System.Linq;

public class Lists
{
    public bool Check(int[] items)
    {
        var a = items.Count() > 0;
        var b = items.Count() == 0;
        var c = items.LongCount() != 0;
        return a && b && c && items.Count() >= 1;
    }
}
