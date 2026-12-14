using System;

public class Client
{
    public Uri BaseUrl { get; set; }

    public void Open(string requestUri)
    {
    }

    public void Open(Uri requestUri)
    {
    }

    public Uri GetUri() => null;

    public string Hurl { get; set; }

    public string Curl { get; set; }

    public string Name { get; set; }

    private string privateUrl;

    public string downloadUrn;

    public int Url { get; set; }

    public override string ToString() => "";
}

internal class Hidden
{
    public string BaseUrl { get; set; }
}

public interface IFetcher
{
    void Fetch(Uri address);
}

public class Fetcher : IFetcher
{
    public string Url { get; set; }

    public void Fetch(Uri address)
    {
    }
}
