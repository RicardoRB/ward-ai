using System.Net;

public class Setup
{
    public void Run()
    {
        ServicePointManager.SecurityProtocol = SecurityProtocolType.SystemDefault;
        // ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
        var text = "SecurityProtocolType.Tls12";
        var other = ProtocolKind.Tls12;
    }
}
