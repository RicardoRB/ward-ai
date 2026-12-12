public class Person
{
    private string name;
    private int age;

    public string Name
    {
        get { return name; }
        set { name = value; }
    }

    public int Age => age;

    public int Years { get; set; }

    // public string Name { get { return Name; } }
    private string text = "public string Name { get { return Name; } }";
}
