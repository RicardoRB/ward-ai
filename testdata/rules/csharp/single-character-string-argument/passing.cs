using System.Text;

public class Chars
{
    public bool Check(string text, StringBuilder sb)
    {
        sb.Append('a');
        sb.Append("ab");
        var parts = text.Split(",");
        var tab = text.Contains("tab");
        var e = text.StartsWith("");
        return tab && e && parts.Length > 0;
    }

    // sb.Append("a");
    private string text = "sb.Append(\"a\");";
}
