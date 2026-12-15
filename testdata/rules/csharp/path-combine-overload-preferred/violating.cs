using System.IO;

public class Files
{
    public string Find(string root, string folder, string name)
    {
        var a = Path.Combine(Path.Combine(root, folder), name);
        var b = Path.Combine(root, Path.Combine(folder, name));
        var c = Path.Combine(Path.Combine(Path.Combine(root, folder), name), "x.txt");
        var d = Path.Join(Path.Join(root, folder), name);
        return a + b + c + d;
    }
}
