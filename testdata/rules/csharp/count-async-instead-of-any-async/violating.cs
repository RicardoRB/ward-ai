using System.Linq;
using System.Threading.Tasks;
using Microsoft.EntityFrameworkCore;

public sealed class Orders
{
    public async Task<bool> HasAny(IQueryable<string> rows) => await rows.CountAsync() > 0;

    public async Task<bool> NoneAtAll(IQueryable<string> rows) => await rows.CountAsync() == 0;

    public async Task<bool> NotEmpty(IQueryable<string> rows) => (await rows.LongCountAsync()) != 0;

    public async Task<bool> Reversed(IQueryable<string> rows) => 0 < await rows.CountAsync();

    public async Task<string> Pick(IQueryable<string> rows) => await rows.CountAsync() != 0 ? "some" : "none";
}
