public class Ends
{
    public int Last(int[] items)
    {
        return items[items.Length - 1];
    }

    public string Tail(System.Collections.Generic.List<string> names)
    {
        return names[names.Count - 2];
    }

    public async System.Threading.Tasks.Task<int> Awaited(System.Linq.IQueryable<int> query, System.Collections.Generic.IEnumerable<int> seen)
    {
        var rows = await query.ToListAsync().ConfigureAwait(false);
        var copy = new System.Collections.Generic.List<int>(seen);
        var made = new List<int>(seen.Where(x => x.GetHashCode() > 0)) { 1 };
        return rows[rows.Count - 1] + made[made.Count - 1];
    }
}
