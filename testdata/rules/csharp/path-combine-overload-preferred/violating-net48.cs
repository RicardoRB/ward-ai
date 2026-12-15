using System.IO;

public class Files
{
    public string Find(string root, string folder, string name)
    {
        var a = Path.Combine(Path.Combine(root, folder), name);
        var d = Path.Join(Path.Join(root, folder), name);
        return a + d;
    }
}
