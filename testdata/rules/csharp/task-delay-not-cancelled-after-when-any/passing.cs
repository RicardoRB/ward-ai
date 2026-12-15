using System.Threading;
using System.Threading.Tasks;

public class Racer
{
    public async Task WithToken(Task work, CancellationToken token)
    {
        await Task.WhenAny(work, Task.Delay(1000, token));
    }

    public async Task LocalWithToken(Task work, CancellationToken token)
    {
        var timeout = Task.Delay(1000, token);
        await Task.WhenAny(work, timeout);
    }

    public async Task TwoTasks(Task first, Task second)
    {
        await Task.WhenAny(first, second);
    }

    public async Task Reassigned(Task work, CancellationToken token)
    {
        var timeout = Task.Delay(1000);
        timeout = Task.Delay(1000, token);
        await Task.WhenAny(work, timeout);
    }

    public async Task Waits(Task work)
    {
        await Task.WhenAll(work, Task.Delay(1000));
        await Task.Delay(1000);
    }
}
