using System.IO;
using System.Threading.Tasks;

public class Worker
{
    public async Task CopyAsync(Stream input, FileStream output, StreamReader reader, StreamWriter writer)
    {
        var buffer = new byte[16];
        input.Read(buffer, 0, 16);
        output.Write(buffer, 0, 16);
        output.Flush();
        var all = reader.ReadToEnd();
        writer.WriteLine("done");
        await Task.Delay(1);
    }

    public async Task<int> BlockAsync(Task other, Task<int> number)
    {
        other.Wait();
        return number.Result;
    }
}
