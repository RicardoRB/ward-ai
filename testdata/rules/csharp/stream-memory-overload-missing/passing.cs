using System;
using System.IO;
using System.Threading;
using System.Threading.Tasks;

public class Pump
{
    public async Task Copy(Stream input, Memory<byte> memory, byte[] buffer, Gate gate)
    {
        int read = await input.ReadAsync(memory);
        await gate.WriteAsync(buffer, 0, read);
        await input.CopyToAsync(input);
    }
}

public class Gate
{
    public Task WriteAsync(byte[] buffer, int offset, int count)
    {
        return Task.CompletedTask;
    }
}

public abstract class Counting : Stream
{
    public override Task<int> ReadAsync(byte[] buffer, int offset, int count, CancellationToken token)
    {
        return Task.FromResult(0);
    }

    public override ValueTask<int> ReadAsync(Memory<byte> buffer, CancellationToken token)
    {
        return new ValueTask<int>(0);
    }
}
