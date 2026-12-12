public class Person
{
    private string name;

    public string Name
    {
        get => name;
        set => name = value;
    }

    public string Other
    {
        get
        {
            var n = name;
            return n;
        }
    }

    public string Auto { get; set; }

    // public string Name { get { return name; } }
    private string text = "public string Name { get { return name; } }";
}
