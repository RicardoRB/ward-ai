using System.IO;
using System.Threading.Tasks;

public class Worker
{
    public void Sync(StreamReader reader)
    {
        while (!reader.EndOfStream)
        {
            reader.ReadLine();
        }
    }

    public async Task Run(StreamReader reader, Other other)
    {
        string line;
        while ((line = await reader.ReadLineAsync()) != null) { }
        var done = other.EndOfStream;
    }
}

public class Other
{
    public bool EndOfStream => true;
}
