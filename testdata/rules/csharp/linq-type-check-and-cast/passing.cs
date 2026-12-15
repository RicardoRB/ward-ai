using System.Collections.Generic;
using System.Linq;

class Bag
{
    public Bag Where(System.Func<object, bool> test) { return this; }
    public IEnumerable<int> Cast<T>() { return new int[0]; }
}

class Items
{
    IEnumerable<int> Other(IEnumerable<object> objects, Bag bag, int[] known)
    {
        var a = objects.OfType<int>();
        var b = objects.Where(x => x is int).Cast<long>();
        var c = objects.Where(x => x is int y && y > 0).Cast<int>();
        var d = objects.Where(x => x is string).Select(x => (int)x);
        var e = objects.Where(x => x is int).Select(x => ((int)x) + 1);
        var f = objects.Where(x => { return x is int; }).Cast<int>();
        var g = bag.Where(x => x is int).Cast<int>();
        var h = unknown.Where(x => x is int).Cast<int>();
        var i = objects.Where(x => x != null).Cast<int>();
        return a;
    }
}
