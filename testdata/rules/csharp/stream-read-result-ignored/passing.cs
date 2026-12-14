using System.IO;
using System.Threading.Tasks;

public class Worker
{
    public async Task Run(Stream stream, MemoryStream memory, byte[] buffer, Reader other)
    {
        int count = stream.Read(buffer, 0, buffer.Length);
        var more = await stream.ReadAsync(buffer, 0, 2);
        if (memory.Read(buffer, 0, 4) < 4) { }
        other.Read(buffer, 0, 1);
        stream.Write(buffer, 0, 1);
        stream.ReadExactly(buffer, 0, 1);
    }
}

public class Reader
{
    public int Read(byte[] buffer, int offset, int count) => 0;
}
