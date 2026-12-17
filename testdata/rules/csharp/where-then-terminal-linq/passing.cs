using System.Linq;

public class Queries
{
    public bool Run(int[] items)
    {
        var a = items.Any(x => x > 1);
        var b = items.Where(x => x > 2).Select(x => x).ToList();
        var c = items.Where(x => x > 3).First(x => x > 5);
        return a && b.Count > 0 && c > 0;
    }

    // var a = items.Where(x => x > 1).Any();
    private string text = "var a = items.Where(x => x > 1).Any();";
}
