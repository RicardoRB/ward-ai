using System.Net;

public class Setup
{
    public void Run()
    {
        ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
        ServicePointManager.SecurityProtocol = System.Net.SecurityProtocolType.Tls13;
    }
}
