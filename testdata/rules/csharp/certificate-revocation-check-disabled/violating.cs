public class Client
{
    public object Make()
    {
        var handler = new HttpClientHandler { CheckCertificateRevocationList = false };
        handler.CheckCertificateRevocationList = false;
        return handler;
    }
}
