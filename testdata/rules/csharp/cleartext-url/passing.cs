using System;
using System.Collections.Generic;
using System.Net.Http;

public class Samples
{
    public const string Namespace = "http://schemas.microsoft.com/winfx/2006/xaml";
    public const string W3 = "http://www.w3.org/2001/XMLSchema";
    public const string Local = "http://localhost:5000/health";
    public const string Secure = "https://api.shop-example.test/v1";

    public string BaseUrl = "https://api.shop-example.test/v1";
    public string Loopback = "http://127.0.0.1:8080/";
    public string Emulator = "http://10.0.2.2:11632/";

    // client.GetStringAsync("http://api.shop-example.test/v1");
    public string Remark => "see http://docs.shop-example.test/ for http usage";

    public void Values(Options options)
    {
        // an address kept as data: it is never connected to
        var link = new Uri("http://sample.shop-example.test/page");
        var item = new Dictionary<string, string> { ["link"] = "http://sample.shop-example.test/page" };
        Check("http://sample.shop-example.test", link);
        Document.Namespace = "http://tempuri.shop-example.test/set.xsd";
        item.Address = "http://sample.shop-example.test/page";
        var data = new Options { Uri = new Uri("http://testuri.shop-example.test") };
        options.Address = new("https://basket.shop-example.test");
    }

    public string Fetch(HttpClient client)
    {
        return client.GetStringAsync("https://files.shop-example.test/large.json").Result;
    }

    private static void Check(string expected, Uri actual) { }
}

public class Options
{
    public Uri Address { get; set; }
}

public static class Document
{
    public static string Namespace;
}
