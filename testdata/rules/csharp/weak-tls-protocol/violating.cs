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

public class Enabling
{
    public void Add(SslProtocols wanted)
    {
        ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls; // stays
        var masked = wanted & SslProtocols.Tls11; // stays
        var inverted = ~SslProtocols.Ssl3; // stays
        Use(wanted | SslProtocols.Ssl2); // stays
    }
}
