public class Endpoints
{
    public const string Api = "http://api.shop-example.test/v1";
    public readonly string Verbatim = @"http://files.shop-example.test/";

    public System.Uri Build()
    {
        return new System.Uri("http://203.0.113.9/status");
    }
}
