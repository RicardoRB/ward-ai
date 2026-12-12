using System.IO;

public class Files
{
    public void Run(string path)
    {
        using var stream = File.OpenRead(path);
        stream.ReadByte();
    }

    public void Scoped(string path)
    {
        using (var stream = File.OpenRead(path))
        {
            stream.ReadByte();
        }

        Done();
    }

    private void Done() { }

    // using (var stream = File.OpenRead(path)) { }
    private string text = "using (var stream = File.OpenRead(path)) { }";
}
