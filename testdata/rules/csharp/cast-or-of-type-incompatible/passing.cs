using System.Collections;
using System.Collections.Generic;
using System.Linq;

public class Conversions
{
    public void Run(IEnumerable<int> ints, ArrayList list, IEnumerable<object> objects, int[] array, IEnumerable<int?> nullable)
    {
        var a = ints.Cast<int>();
        var b = list.Cast<long>();
        var c = objects.Cast<long>();
        var d = array.Cast<object>();
        var e = ints.Cast<Missing>();
        var f = nullable.OfType<int>();
        var g = ints.Select(i => (long)i);
    }
}
