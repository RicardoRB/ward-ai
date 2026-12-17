using System.IO;
using System.Threading.Tasks;

public class Pipeline
{
    private static Task CopyAsync(Stream stream) => Task.Delay(1);

    private static void Consume(Stream stream)
    {
    }

    public async Task Awaited(string path)
    {
        using var stream = File.OpenRead(path);
        await CopyAsync(stream);
    }

    public async Task Stored(string path)
    {
        using var stream = File.OpenRead(path);
        var copy = CopyAsync(stream);
        await copy;
    }

    public void Synchronous(string path)
    {
        using var stream = File.OpenRead(path);
        Consume(stream);
    }

    public void NotDisposedHere(Stream stream)
    {
        CopyAsync(stream);
    }

    public void OtherValue(string path)
    {
        using var stream = File.OpenRead(path);
        CopyAsync(File.OpenRead(path + "2"));
        Task.Run(() => path.Length);
    }

    public void ReadMember(string path)
    {
        using var stream = File.OpenRead(path);
        Task.Delay(stream.ReadByte());
    }
}
