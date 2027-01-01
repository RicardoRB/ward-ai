using System.Text;

public class Chars
{
    private readonly StringBuilder output = new StringBuilder();

    public int Check(string text, StringBuilder sb, string? maybe)
    {
        // No project says which frameworks are targeted, so only the overloads every one has count.
        sb.Append("a");
        output.Append("\n");
        var at = text.IndexOf("/") + text.LastIndexOf("\"");
        var other = maybe?.IndexOf("\u0041");
        var dot = text.IndexOf("\x2e");
        var onlyWithAProject = text.Contains("x") || text.StartsWith("y") || text.EndsWith("z");
        return at + dot + (onlyWithAProject ? 1 : other ?? 0);
    }
}

public class InMemory
{
    public void Find(System.Collections.Generic.List<string> names)
    {
        var at = names.Where(n => n.IndexOf("a") > 0); // stays
    }
}
