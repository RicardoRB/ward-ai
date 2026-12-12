using System.Text;

public class Chars
{
    public bool Check(string text, StringBuilder sb)
    {
        sb.Append("a");
        var tab = text.Contains("\t");
        return text.StartsWith("/") && text.EndsWith("x") && tab;
    }
}
