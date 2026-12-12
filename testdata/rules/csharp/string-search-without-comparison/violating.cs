public class Paths
{
    public bool Check(string path)
    {
        var a = path.StartsWith("/api");
        var b = path.IndexOf("x");
        return path.EndsWith(".cs") && a && b > 0;
    }
}
