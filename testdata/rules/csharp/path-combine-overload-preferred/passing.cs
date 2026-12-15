using System.IO;

public class Files
{
    private static string Combine(string a, string b) => a + b;

    public string Find(string root, string folder, string name)
    {
        var a = Path.Combine(root, folder, name);
        var b = Path.Combine(root, folder);
        var c = Path.Combine(Path.GetFullPath(root), name);
        var d = Path.Join(Path.Combine(root, folder), name);
        var e = Path.Combine(Combine(root, folder), name);
        var f = Path.Combine(Path.GetDirectoryName(root), Path.GetFileName(name));
        return a + b + c + d + e + f;
    }
}
