using System;

public class Paths
{
    public bool Check(string path, string prefix)
    {
        var a = path.StartsWith("/api", StringComparison.Ordinal);
        var b = path.StartsWith(prefix);
        var c = path.Contains("x");
        return a && b && c;
    }

    // path.StartsWith("/api");
    private string text = "path.StartsWith(\"/api\");";
}
