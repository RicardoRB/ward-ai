using System.Threading.Tasks;

public class Worker
{
    public async Task Run(Task first, Task<int> second)
    {
        await Task.WhenAll(first);
        await Task.WhenAll(second);
        Task.WaitAll(first);
        await Task.WhenAll(Load());
    }

    private Task Load() => Task.CompletedTask;
}
