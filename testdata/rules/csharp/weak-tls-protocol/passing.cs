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

public class Restrictions
{
    public void Remove()
    {
        ServicePointManager.SecurityProtocol &= ~SecurityProtocolType.Ssl3;
        ServicePointManager.SecurityProtocol &= ~(SecurityProtocolType.Tls | SecurityProtocolType.Tls11);
    }

    public SslProtocols Strip(SslProtocols wanted) => wanted & ~SslProtocols.Tls;

    public bool Uses(SslProtocols wanted)
    {
        return (wanted & SslProtocols.Tls) != 0 || wanted.HasFlag(SslProtocols.Tls11) || wanted == SslProtocols.Ssl3;
    }
}
