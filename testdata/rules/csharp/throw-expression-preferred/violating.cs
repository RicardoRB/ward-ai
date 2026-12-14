using System;

public class Person
{
    private readonly string name;
    private readonly string city;

    public Person(string name, string city)
    {
        if (name == null)
        {
            throw new ArgumentNullException(nameof(name));
        }
        this.name = name;

        if (null == city) throw new ArgumentNullException(nameof(city));
        this.city = city;
    }

    public void Set(object value)
    {
        if (value is null) throw new ArgumentNullException(nameof(value));
        Value = value;
    }

    public object Value { get; set; }
}
