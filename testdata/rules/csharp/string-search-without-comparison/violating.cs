using System.Linq;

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

public class Collected
{
    public class Record
    {
        public string Message { get; set; }
    }

    private string stored;
    public string Stored { set { if (value.StartsWith("h")) stored = value; } }
    public System.Collections.Generic.IList<Record> Records { get; } = new System.Collections.Generic.List<Record>();

    public bool Check(System.Collections.Generic.IList<string> errors, string[] names, System.Collections.Generic.Dictionary<string, string> map, System.Type type)
    {
        var first = errors[0].StartsWith("a") || names[1].EndsWith("b") || map["k"].IndexOf("c") > 0;
        var viaProperty = Records[0].Message.StartsWith("d");
        try
        {
            type.GetHashCode();
        }
        catch (System.InvalidOperationException ex)
        {
            first = ex.Message.StartsWith("e");
        }
        foreach (var name in names)
        {
            first = name.LastIndexOf("f") > 0;
        }
        return first || viaProperty;
    }
}
