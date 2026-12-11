using System.Net;

public class Connections
{
    public NetworkCredential Create(string password)
    {
        return new NetworkCredential("service", password);
    }

    public string Sql(string password)
    {
        return "Server=db.example-shop.test;Database=shop;Integrated Security=true;" + password;
    }

    public string Template()
    {
        return "Server=db.example-shop.test;User Id=app;Password={0};";
    }

    public string Describe()
    {
        // new NetworkCredential("service", "p4ssw0rd-value")
        return "Password prompt";
    }
}
