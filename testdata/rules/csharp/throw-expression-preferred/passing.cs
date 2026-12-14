using System;

public class Person
{
    private readonly string name;
    private readonly string city;

    public Person(string name, string city)
    {
        this.name = name ?? throw new ArgumentNullException(nameof(name));

        if (city == null)
        {
            throw new ArgumentNullException(nameof(city));
        }
        else
        {
            Log();
        }
        this.city = city;
    }

    public void Other(string a, string b)
    {
        if (a == null) throw new ArgumentNullException(nameof(a));
        Log();
        this.name = a;
        if (a == null) throw new ArgumentNullException(nameof(a));
        this.city = b;
        if (a == null) throw new ArgumentNullException(nameof(a));
        this.city = a.Trim();
        if (a == null)
        {
            Log();
            throw new ArgumentNullException(nameof(a));
        }
        this.city = a;
    }

    private void Log()
    {
    }
}
