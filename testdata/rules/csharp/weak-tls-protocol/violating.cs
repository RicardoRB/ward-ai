using System.Net;
using System.Security.Authentication;

public class Client
{
    public void Configure(System.Net.Http.HttpClientHandler handler)
    {
        handler.SslProtocols = SslProtocols.Tls | SslProtocols.Tls12;
        ServicePointManager.SecurityProtocol = SecurityProtocolType.Ssl3;
        var old = System.Security.Authentication.SslProtocols.Tls11;
    }
}
