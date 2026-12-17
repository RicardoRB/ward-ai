using System.Net.Http;

public class Clients
{
    private const int Limit = 64;

    public HttpClientHandler Make(int configured)
    {
        var handler = new HttpClientHandler { MaxResponseHeadersLength = 128 };
        handler.MaxResponseHeadersLength = 1;
        handler.MaxResponseHeadersLength = configured;
        handler.MaxResponseHeadersLength = Limit;
        var other = new Custom { MaxResponseHeadersLength = 512 };
        other.MaxResponseHeadersLength = 300;
        return handler;
    }
}

public class Custom
{
    public int MaxResponseHeadersLength { get; set; }
}
