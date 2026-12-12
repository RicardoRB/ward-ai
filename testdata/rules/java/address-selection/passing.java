import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;

class T {
    void f(String host, int port) throws Exception {
        InetAddress[] all = InetAddress.getAllByName(host);
        Object local = InetAddress.getLoopbackAddress();
        Object target = new InetSocketAddress(port);
        Socket socket = new Socket();
        // InetAddress.getByName(host)
        String s = "InetAddress.getByName(host)";
    }
}
