import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;

class T {
    void f(String host, int port) throws Exception {
        InetAddress address = InetAddress.getByName(host);
        Socket socket = new Socket(host, port);
        Object target = new InetSocketAddress(host, port);
    }
}

class NotLiterals {
    void f() throws Exception {
        InetAddress named = InetAddress.getByName("cafe.example");
    }
}

class NotAnAddress {
  Object f() throws Exception {
    return InetAddress.getByName("999.300.1.1"); // BAD
  }
}
