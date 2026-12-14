using System.IO;
using System.Threading.Tasks;

public class Worker
{
    public async Task Run(Stream stream, MemoryStream memory, byte[] buffer)
    {
        stream.Read(buffer, 0, buffer.Length);
        await stream.ReadAsync(buffer, 0, buffer.Length);
        memory.Read(buffer, 0, 4);
        await stream.ReadAsync(buffer, 0, 2).ConfigureAwait(false);
    }
}
