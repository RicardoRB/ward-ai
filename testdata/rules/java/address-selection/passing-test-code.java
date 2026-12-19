import java.net.InetAddress;
import java.net.InetSocketAddress;

class FakeServer {
    Object bind(String host, int port) throws Exception {
        Object target = new InetSocketAddress(host, port);
        return InetAddress.getByName(host);
    }
}
