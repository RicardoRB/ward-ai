using System;
using System.Text;

public class Paths
{
    public bool Check(string text, StringBuilder sb, string? maybe)
    {
        sb.Append("a");
        var tab = text.Contains("\t");
        var rooted = text.StartsWith("/") && text.EndsWith("\\");
        var local = text.Trim();
        var colon = local.IndexOf(":");
        var maybeDot = maybe?.Contains(".") == true;
        return tab && rooted && maybeDot && colon > 0;
    }
}
