using System.Collections.Generic;

public class Seen
{
    private readonly HashSet<string> names = new HashSet<string>();
    private readonly HashSet<string> other = new HashSet<string>();

    private string Next() => "n";

    private void Log() { }

    public void Record(string name, bool ready)
    {
        if (names.Add(name)) Log();
        if (!names.Contains(name)) { names.Add(name); Log(); }
        if (!names.Contains(name)) names.Add("other");
        if (!names.Contains(name)) names.Add(name); else Log();
        if (!names.Contains(Next())) names.Add(Next());
        if (!names.Contains(name)) other.Add(name);
        if (names.Contains(name)) names.Add(name);
        if (!names.Contains(name) && ready) names.Add(name);
        if (!names.Contains(name)) names.Remove(name);
        var list = new List<string>();
        if (!list.Contains(name)) list.Add(name);
        if (list.Contains(name)) list.Remove(name);
    }
}
