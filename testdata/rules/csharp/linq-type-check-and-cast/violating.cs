using System.Collections.Generic;
using System.Linq;

class Items
{
    IEnumerable<int> Cast(IEnumerable<object> objects)
    {
        return objects.Where(a => a is int).Cast<int>();
    }

    IEnumerable<string> Select(List<object> objects)
    {
        return objects.Where(o => o is string).Select(o => (string)o);
    }

    IEnumerable<Items> Array(object[] objects)
    {
        return objects.Where(o => o is Items).Select(x => (Items)x);
    }
}
