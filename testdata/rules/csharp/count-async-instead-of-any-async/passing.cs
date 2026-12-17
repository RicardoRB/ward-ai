using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.EntityFrameworkCore;

public sealed class Orders
{
    public async Task<bool> Any(IQueryable<string> rows) => await rows.AnyAsync();

    public async Task<bool> AtLeastThree(IQueryable<string> rows) => await rows.CountAsync() > 2;

    public async Task<bool> Exactly(IQueryable<string> rows) => await rows.CountAsync() == 5;

    public async Task<int> Total(IQueryable<string> rows) => await rows.CountAsync();

    public async Task<bool> Stored(IQueryable<string> rows)
    {
        var count = await rows.CountAsync();
        return count > 0;
    }

    // An in-memory sequence has no CountAsync of Entity Framework to replace.
    public bool Memory(IEnumerable<string> rows) => rows.Count() > 0;

    // A method with this name on another type is not the one this reads.
    public async Task<bool> Own(Counter counter) => await counter.CountAsync() > 0;
}

public sealed class Counter
{
    public Task<int> CountAsync() => Task.FromResult(0);
}
