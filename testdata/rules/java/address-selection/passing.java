import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;

class T {
    void f(String host, int port) throws Exception {
        InetAddress[] all = InetAddress.getAllByName(host);
        Object local = InetAddress.getLoopbackAddress();
        Object target = new InetSocketAddress(port);
        Socket socket = new Socket();
        Object loopback = new InetSocketAddress(InetAddress.getLoopbackAddress(), port);
        Object named = new InetSocketAddress("localhost", port);
        Object numeric = new Socket("127.0.0.1", port);
        InetAddress self = InetAddress.getByName("localhost");
        // InetAddress.getByName(host)
        String s = "InetAddress.getByName(host)";
    }
}

class Literals {
    void f() throws Exception {
        InetAddress four = InetAddress.getByName("10.0.0.1");
        InetAddress six = InetAddress.getByName("2001:db8::7");
        Object target = new InetSocketAddress("192.168.1.20", 80);
    }
}
