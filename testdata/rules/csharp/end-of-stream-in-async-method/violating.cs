using System.IO;
using System.Threading.Tasks;

public class Worker
{
    public async Task Run(StreamReader reader)
    {
        while (!reader.EndOfStream)
        {
            await reader.ReadLineAsync();
        }
    }
}
