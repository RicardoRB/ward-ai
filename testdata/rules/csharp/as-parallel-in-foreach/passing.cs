using System.Collections.Generic;
using System.Linq;

public class Fast
{
    public IEnumerable<int> AsParallel()
    {
        return new int[0];
    }
}

public class Work
{
    public void Run(List<int> list, Fast fast)
    {
        foreach (var item in list)
        {
        }
        var query = list.AsParallel();
        query.ForAll(x => { });
        foreach (var item in fast.AsParallel())
        {
        }
        foreach (var item in list.AsParallel().Select(x => x + 1))
        {
        }
    }
}
