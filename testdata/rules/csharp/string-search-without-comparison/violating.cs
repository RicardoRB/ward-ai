public class Paths
{
    public bool Check(string path)
    {
        var a = path.StartsWith("/api");
        var b = path.IndexOf("x");
        return path.EndsWith(".cs") && a && b > 0;
    }
}

public class Names
{
    private string title = "name";
    public string Label { get; set; }

    public bool Check(string value)
    {
        string typed = value;
        var copy = value;
        var found = typed.LastIndexOf("-") + copy.IndexOf(@"\") + this.title.IndexOf("n");
        return Label.StartsWith("a") || title.EndsWith("z") || found > 0;
    }

    // the search of a string in a comparison that asks only whether it occurs is index-of-contains-comparison's
    public bool Contained(string value) => value.IndexOf("a") >= 0 || value.IndexOf("b") == -1;
}
