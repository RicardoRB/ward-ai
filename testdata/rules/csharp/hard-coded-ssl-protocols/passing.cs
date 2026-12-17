using System.Security.Authentication;

public class Setup
{
    public object Run(HttpClientHandler handler)
    {
        handler.SslProtocols = SslProtocols.None;
        // handler.SslProtocols = SslProtocols.Tls12;
        var text = "SslProtocols.Tls12";
        return ProtocolKind.Tls12;
    }
}
