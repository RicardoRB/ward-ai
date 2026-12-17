public class Person
{
    public string Name;
    public int Age;
}

public class Builder
{
    public Person Make()
    {
        var p = new Person();
        p.Name = "a";
        p.Age = 3;
        return p;
    }

    public Person Typed()
    {
        Person p = new Person();
        p.Name = "b";
        return p;
    }
}
