import static org.mockito.Mockito.when;

class Converter {
  final String convert(String value) {
    return value.trim();
  }

  static String shout(String value) {
    return value.toUpperCase();
  }

  String plain(String value) {
    return value;
  }
}

class ConverterTest {
  void stubsFinal(Converter converter) {
    when(converter.convert("a")).thenReturn("b");
  }

  void stubsStatic() {
    when(Converter.shout("a")).thenReturn("b");
  }
}
