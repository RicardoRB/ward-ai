using System;
using System.Collections.Generic;
using System.Threading.Tasks;

public class Worker
{
    public async Task RunAsync()
    {
        await Task.Delay(1);
    }

    public Task<int> CountAsync() => Task.FromResult(3);

    public async Task<int> LoopAsync(IAsyncEnumerable<int> items)
    {
        var sum = 0;
        await foreach (var item in items)
        {
            sum += item;
        }
        return sum;
    }

    public async Task DisposeAsync(IAsyncDisposable resource)
    {
        await using var scope = resource;
    }

    public async IAsyncEnumerable<int> Numbers()
    {
        yield return 1;
    }

    public async Task WrapAsync()
    {
        Func<Task> inner = async () => await Task.Delay(1);
        await inner();
    }

    public void Plain()
    {
        Func<int> f = () => 1;
    }
}
