using System.IO;
using System.Threading;
using System.Threading.Tasks;

public class Pump
{
    public async Task Copy(Stream input, FileStream output, byte[] buffer)
    {
        int read = await input.ReadAsync(buffer, 0, buffer.Length);
        await output.WriteAsync(buffer, 0, read, CancellationToken.None);
    }
}

public abstract class Counting : Stream
{
    public override Task<int> ReadAsync(byte[] buffer, int offset, int count, CancellationToken token)
    {
        return Task.FromResult(0);
    }
}
