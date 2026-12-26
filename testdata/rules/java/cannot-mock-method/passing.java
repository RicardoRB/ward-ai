import static org.mockito.Mockito.when;

class Converter {
  final String convert(String value) {
    return value.trim();
  }

  String plain(String value) {
    return value;
  }
}

class ConverterTest {
  void stubsPlain(Converter converter) {
    when(converter.plain("a")).thenReturn("b");
  }

  void callsFinalDirectly(Converter converter) {
    converter.convert("a");
  }
}
