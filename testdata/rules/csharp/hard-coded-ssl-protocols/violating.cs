using System.Security.Authentication;

public class Setup
{
    public object Run(HttpClientHandler handler)
    {
        handler.SslProtocols = SslProtocols.Tls12;
        return System.Security.Authentication.SslProtocols.Tls13;
    }
}
