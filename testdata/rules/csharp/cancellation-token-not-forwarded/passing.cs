using System;
using System.IO;
using System.Threading;
using System.Threading.Tasks;

public class Worker
{
    public async Task Forwards(Stream stream, CancellationToken cancellationToken)
    {
        await Task.Delay(1000, cancellationToken);
        await stream.FlushAsync(cancellationToken);
    }

    public async Task NoToken(Stream stream)
    {
        await Task.Delay(1000);
        await stream.FlushAsync();
    }

    public async Task NotLast(CancellationToken cancellationToken, int seconds)
    {
        await Task.Delay(seconds);
    }

    public async Task TwoTokens(CancellationToken first, CancellationToken second)
    {
        await Task.Delay(1000);
    }

    public async Task Deferred(CancellationToken cancellationToken)
    {
        Func<Task> later = () => Task.Delay(1000);
        async Task Local() { await Task.Delay(10); }
        await later();
        await Local();
    }

    public async Task Explicit(CancellationToken cancellationToken)
    {
        await Task.Delay(1000, CancellationToken.None);
        await Task.Delay(1000, default);
        await Task.Yield();
    }
}
