using System.IO;
using System.Threading.Tasks;

public class Worker
{
    public async Task CopyAsync(Stream input, StreamReader reader)
    {
        var buffer = new byte[16];
        await input.ReadAsync(buffer, 0, 16);
        var all = await reader.ReadToEndAsync();
    }

    public void Blocking(Stream input, Task other)
    {
        input.Read(new byte[1], 0, 1);
        other.Wait();
    }

    public async Task Memory(MemoryStream memory, StreamWriter writer, TextWriter text)
    {
        memory.Write(new byte[1], 0, 1);
        writer.Write(5);
        text.WriteLine("x");
        await Task.Yield();
    }

    public async Task<int> Completed(Task<int> number)
    {
        if (number.IsCompleted)
        {
            return number.Result;
        }
        return await number;
    }

    public async Task Deferred(Stream input)
    {
        await Task.Run(() => input.Read(new byte[1], 0, 1));
    }

    public async Task Unknown(Missing input)
    {
        input.Read(new byte[1], 0, 1);
        await Task.Yield();
    }

    public async Task Local(Task other, Task<int> number)
    {
        await other;
        var value = await number;
    }
}
