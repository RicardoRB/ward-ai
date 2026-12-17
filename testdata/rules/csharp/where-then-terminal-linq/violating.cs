using System.Linq;

public class Queries
{
    public bool Run(int[] items)
    {
        var a = items.Where(x => x > 1).Any();
        var b = items.Where(x => x > 2).FirstOrDefault();
        return items.Where(x => x > 3).Count() > 0 && a && b == 0;
    }
}
