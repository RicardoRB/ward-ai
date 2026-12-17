using Amazon.CDK.AWS.EC2;

public class Network
{
    public void Open(SecurityGroup group)
    {
        group.AddIngressRule(Peer.AnyIpv4(), Port.Tcp(22), "ssh");
        group.AddIngressRule(Peer.AnyIpv4(), Port.AllTraffic());
    }
}
