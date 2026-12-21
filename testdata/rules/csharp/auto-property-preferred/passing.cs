public class Person
{
    private string name;
    private int age;
    private int height;
    private int weight;
    private string city = "x";
    private long id;
    private int shared;

    public string Name
    {
        get { return name; }
        set { name = value; }
    }

    public int Age
    {
        get { return age; }
    }

    public int Height
    {
        get { return height; }
        set { height = value < 0 ? 0 : value; }
    }

    public int Weight
    {
        get { return weight; }
        set { weight = value; }
    }

    public string City
    {
        get { return city; }
        set { city = value; }
    }

    public int Id
    {
        get { return (int)id; }
        set { id = value; }
    }

    public int Shared
    {
        get { return shared; }
        set { shared = value; }
    }

    public override string ToString() => name;

    public void Reset()
    {
        weight = 0;
        shared = 0;
    }
}

public partial class Ledger
{
    private int entries;

    public int Entries
    {
        get { return entries; }
        set { entries = value; }
    }

    public class Row
    {
        private string label;

        public string Label
        {
            get { return label; }
            set { label = value; }
        }
    }
}
