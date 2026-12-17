using System.IO;
using System.Threading.Tasks;

public class Pipeline
{
    private static Task CopyAsync(Stream stream) => Task.Delay(1);

    public void Fire(string path)
    {
        using var stream = File.OpenRead(path);
        CopyAsync(stream);
    }

    public void FireInStatement(string path)
    {
        using (var stream = File.OpenRead(path))
        {
            _ = CopyAsync(stream);
            Task.Run(() => stream.ReadByte());
        }
    }
}
