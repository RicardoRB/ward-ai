using System.Net;
using System.Security.Authentication;

public class Client
{
    public void Configure(System.Net.Http.HttpClientHandler handler)
    {
        handler.SslProtocols = SslProtocols.Tls12 | SslProtocols.Tls13;
        ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
        handler.SslProtocols = SslProtocols.None;
    }

    public string Describe()
    {
        // SslProtocols.Tls11
        return "SslProtocols.Ssl3 SecurityProtocolType.Tls";
    }
}
