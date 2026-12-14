public class Person
{
    public string Name;
    public int Age;
}

public class Builder
{
    public Person Initializer()
    {
        var p = new Person { Name = "a", Age = 3 };
        return p;
    }

    public Person Separated(int n)
    {
        var p = new Person();
        Log(n);
        p.Name = "c";
        return p;
    }

    public Person ReadsItself()
    {
        var p = new Person();
        p.Name = p.Age.ToString();
        return p;
    }

    public Person OtherTarget(Person other)
    {
        var p = new Person();
        other.Name = "d";
        return p;
    }

    public Person FromCall()
    {
        var p = Create();
        p.Name = "e";
        return p;
    }

    public Person TwoDeclarations()
    {
        Person p = new Person(), q = new Person();
        p.Name = "f";
        return q;
    }

    public void Dynamic()
    {
        dynamic p = new Person();
        p.Name = "g";
    }

    private static void Log(int n) { }

    private static Person Create() { return null; }
}
