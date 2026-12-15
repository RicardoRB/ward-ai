using System.Collections.Generic;
using System.Linq;

public class Conversions
{
    public void Run(IEnumerable<int> ints, List<double> doubles, int[] array)
    {
        var a = ints.Cast<long>();
        var b = doubles.OfType<float>();
        var c = array.Cast<uint>().ToList();
    }
}
