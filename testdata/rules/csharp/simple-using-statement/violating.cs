using System.IO;

public class Files
{
    public void Run(string path)
    {
        using (var stream = File.OpenRead(path))
        {
            stream.ReadByte();
        }
    }
}
