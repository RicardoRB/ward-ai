using Amazon.CDK.AWS.EC2;

public class Network
{
    public void Open(SecurityGroup group)
    {
        group.AddIngressRule(Peer.AnyIpv4(), Port.Tcp(443), "https");
        group.AddIngressRule(Peer.Ipv4("10.0.0.0/16"), Port.Tcp(22), "ssh from the office");
    }

    public string Describe()
    {
        // group.AddIngressRule(Peer.AnyIpv4(), Port.Tcp(22))
        return "group.AddIngressRule(Peer.AnyIpv4(), Port.Tcp(22))";
    }
}
