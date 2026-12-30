using System.Text;

public class Chars
{
    public bool Check(string text, StringBuilder sb)
    {
        sb.Append('a');
        sb.Append("ab");
        sb.Append("");
        var parts = text.Split(",");
        var at = text.IndexOf('/') + text.LastIndexOf("//");
        var surrogates = text.IndexOf("\U0001F600");
        var positioned = text.IndexOf("a", 2);
        var verbatim = text.IndexOf(@"a");
        return parts.Length + at + surrogates + positioned + verbatim > 0;
    }

    // sb.Append("a");
    private string text = "sb.Append(\"a\");";
}

public class Translated
{
    public void Find(System.Linq.IQueryable<string> names)
    {
        var at = names.Where(n => n.IndexOf("a") > 0);
    }
}
