using System.Threading.Tasks;

public class Cache
{
    private ValueTask<int> LoadAsync() => new ValueTask<int>(1);

    private ValueTask SaveAsync() => default;

    private Task StoreAsync() => Task.Delay(1);

    public async Task Awaited()
    {
        await SaveAsync();
        var value = await LoadAsync();
    }

    public async Task<int> StoredOnce()
    {
        var pending = LoadAsync();
        return await pending;
    }

    public async Task<int> Branches(bool fast)
    {
        var pending = LoadAsync();
        if (fast)
        {
            return await pending;
        }
        return await pending + 1;
    }

    public async Task<int> Converted()
    {
        var pending = LoadAsync();
        var task = pending.AsTask();
        await task;
        return await task;
    }

    public void DropTask()
    {
        StoreAsync();
    }

    public async Task<int> Forwarded()
    {
        var pending = LoadAsync();
        Consume(pending);
        return await pending;
    }

    private static void Consume(ValueTask<int> pending)
    {
    }
}
