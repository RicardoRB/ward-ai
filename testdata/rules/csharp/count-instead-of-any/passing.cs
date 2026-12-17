using System.Linq;

public class Lists
{
    public bool Check(int[] items)
    {
        var a = items.Any();
        var b = items.Count() > 1;
        var c = items.Length > 0;
        var d = items.Count(x => x > 0) > 0;
        return a && b && c && d;
    }

    // var a = items.Count() > 0;
    private string text = "var a = items.Count() > 0;";
}
