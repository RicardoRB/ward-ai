using System.IO;
using System.Threading;
using System.Threading.Tasks;

public class Worker
{
    public async Task RunAsync(Stream stream, System.TimeSpan delay, CancellationToken cancellationToken)
    {
        await Task.Delay(1000);
        await Task.Delay(delay);
        await stream.FlushAsync();
    }
}
