public class Person
{
    private string name;
    private int age;

    public string Name
    {
        get { return name; }
        set { name = value; }
    }

    public int Age
    {
        get => this.age;
        set => this.age = value;
    }
}

public partial class Account
{
    private string owner;

    public string Owner
    {
        get { return owner; }
        set { owner = value; }
    }
}

public class Invoice
{
    private decimal total;

    public decimal Total
    {
        get { return total; }
        set { total = value; }
    }
}
