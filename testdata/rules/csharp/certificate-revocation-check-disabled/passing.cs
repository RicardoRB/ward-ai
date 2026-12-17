public class Client
{
    public object Make()
    {
        var handler = new HttpClientHandler { CheckCertificateRevocationList = true };
        // handler.CheckCertificateRevocationList = false;
        var text = "handler.CheckCertificateRevocationList = false;";
        handler.UseCookies = false;
        return handler;
    }
}
