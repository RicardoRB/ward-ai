import com.example.unknown.Base;








class Sample implements java.io.Serializable {
  Helper helper;
  String name;
}

class Custom implements java.io.Serializable {
  Helper helper;

  void writeObject(Object out) {}
}

class Plain {
  Helper helper;
}

class Helper implements java.io.Serializable {
}

class Holder implements java.io.Serializable {
  Object any;
  Object[] several;
  java.util.List<Object> list;
  Extended extended;
}

class Extended extends Base {
}
