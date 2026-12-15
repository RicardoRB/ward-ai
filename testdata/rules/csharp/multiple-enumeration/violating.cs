using System.Collections.Generic;
using System.Linq;

public class Totals
{
    public int Both(IEnumerable<int> numbers)
    {
        var count = numbers.Count();
        var sum = 0;
        foreach (var number in numbers)
        {
            sum += number;
        }
        return sum / count;
    }

    public bool AnyThenList(IEnumerable<string> names)
    {
        if (!names.Any())
        {
            return false;
        }
        var list = names.ToList();
        return list.Count > 0;
    }

    public int Local(IEnumerable<int> source)
    {
        var evens = source.Where(x => x % 2 == 0);
        var first = evens.First();
        var all = evens.ToList();
        return first + all.Count;
    }

    public int AcrossSwitch(IEnumerable<int> numbers, int kind)
    {
        switch (kind)
        {
            case 1:
                numbers.Count();
                break;
            default:
                break;
        }
        return numbers.Sum();
    }

    public int InTry(IEnumerable<int> numbers)
    {
        try
        {
            numbers.Count();
        }
        finally
        {
            numbers.Sum();
        }
        return 0;
    }

    public int InLock(IEnumerable<int> numbers, object gate)
    {
        lock (gate)
        {
            var any = numbers.Any();
        }
        return numbers.Count();
    }

    public int Ternary(IEnumerable<int> numbers, bool flag)
    {
        return (flag ? numbers.Count() : 0) + numbers.Sum();
    }
}
