public class Finds
{
    public bool Check(string text, string part)
    {
        var a = text.Contains(part);
        var b = text.IndexOf(part) > 2;
        var c = text.IndexOf(part, 1) >= 0;
        var d = text.IndexOf(part) == 0;
        return a || b || c || d;
    }

    // var a = text.IndexOf(part) >= 0;
    private string note = "var a = text.IndexOf(part) >= 0;";
}
