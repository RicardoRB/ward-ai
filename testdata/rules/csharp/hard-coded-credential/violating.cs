using System.Net;

public class Connections
{
    public NetworkCredential Create()
    {
        return new NetworkCredential("service", "p4ssw0rd-value");
    }

    public string Sql()
    {
        return "Server=db.example-shop.test;Database=shop;User Id=app;Password=Zx9-secret;";
    }
}
