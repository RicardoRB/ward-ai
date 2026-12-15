using System.Collections.Generic;
using System.Linq;

public class Totals
{
    public int Once(IEnumerable<int> numbers)
    {
        var sum = 0;
        foreach (var number in numbers)
        {
            sum += number;
        }
        return sum;
    }

    public int Branches(IEnumerable<int> numbers, bool count)
    {
        if (count)
        {
            return numbers.Count();
        }
        else
        {
            return numbers.Sum();
        }
    }

    public int Materialized(IEnumerable<int> numbers)
    {
        var list = numbers.ToList();
        return list.Count + list.Sum();
    }

    public int Reassigned(IEnumerable<int> numbers)
    {
        numbers = numbers.ToList();
        return numbers.Count() + numbers.Sum();
    }

    public int Collection(List<int> numbers)
    {
        return numbers.Count() + numbers.Sum();
    }

    public int Early(IEnumerable<int> numbers, bool first)
    {
        if (first)
        {
            return numbers.First();
        }
        return numbers.Count();
    }

    public int Lazy(IEnumerable<int> numbers)
    {
        var evens = numbers.Where(x => x % 2 == 0);
        return evens.Count();
    }

    public int Passed(IEnumerable<int> numbers)
    {
        Consume(numbers);
        return numbers.Count();
    }

    public int InLambda(IEnumerable<int> numbers, IEnumerable<int> others)
    {
        return others.Count(other => numbers.Any(n => n == other));
    }

    private static void Consume(IEnumerable<int> numbers)
    {
    }

    public int SwitchArms(IEnumerable<int> numbers, int kind)
    {
        switch (kind)
        {
            case 1:
                return numbers.Count();
            default:
                return numbers.Sum();
        }
    }

    public int Conditional(IEnumerable<int> numbers, bool flag)
    {
        return flag ? numbers.Count() : numbers.Sum();
    }

    public int CatchOnly(IEnumerable<int> numbers)
    {
        try
        {
            return numbers.Count();
        }
        catch (System.InvalidOperationException)
        {
            return 0;
        }
    }
}
