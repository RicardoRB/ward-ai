using System.Threading.Tasks;

public class Cache
{
    private ValueTask<int> LoadAsync() => new ValueTask<int>(1);

    private ValueTask SaveAsync() => default;

    public void Drop()
    {
        SaveAsync();
    }

    public int Block()
    {
        return LoadAsync().Result;
    }

    public int BlockOnAwaiter()
    {
        return LoadAsync().GetAwaiter().GetResult();
    }

    public async Task<int> Twice()
    {
        var pending = LoadAsync();
        var first = await pending;
        var second = await pending;
        return first + second;
    }
}
