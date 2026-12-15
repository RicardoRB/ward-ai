using System.Collections.Generic;

public class Greeter
{
    public Greeter(Greeter other)
    {
        Name = other.Name;
    }

    public string Name { get; }

    public int Length(string text)
    {
        return text.Length;
    }

    public void Each(List<int> items)
    {
        foreach (var item in items)
        {
        }
    }

    protected string Upper(string value) => value.ToUpper();

    public int First(int[] values)
    {
        return values[0];
    }
}
