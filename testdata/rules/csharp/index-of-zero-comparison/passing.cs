public class Prefixes
{
    public bool Check(string text, string prefix)
    {
        var a = text.StartsWith(prefix);
        var b = text.IndexOf(prefix, 1) == 0;
        var c = text.IndexOf(prefix) == 2;
        return a || b || c;
    }

    // var a = text.IndexOf(prefix) == 0;
    private string note = "var a = text.IndexOf(prefix) == 0;";
}
