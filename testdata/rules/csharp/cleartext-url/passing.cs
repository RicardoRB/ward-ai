public class Endpoints
{
    public const string Api = "https://api.shop-example.test/v1";
    public const string Local = "http://localhost:5000/health";
    public const string Loopback = "http://127.0.0.1:8080/";
    public const string Namespace = "http://schemas.microsoft.com/winfx/2006/xaml";
    public const string W3 = "http://www.w3.org/2001/XMLSchema";

    public string Describe()
    {
        // http://api.shop-example.test/v1
        return "see https://docs.shop-example.test/ for http usage";
    }
}
