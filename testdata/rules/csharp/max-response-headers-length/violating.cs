using System.Net.Http;

public class Clients
{
    public HttpClientHandler Make()
    {
        HttpClientHandler handler = new HttpClientHandler { MaxResponseHeadersLength = 512 };
        handler.MaxResponseHeadersLength = 300;
        return handler;
    }
}
