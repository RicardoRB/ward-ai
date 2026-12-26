import java.util.Date;

class Dates {
  Date fine() {
    return new Date(120, 11, 31);
  }

  Date millis() {
    return new Date(2020);
  }

  Date computed(int year) {
    return new Date(year, 11, 15);
  }

  Date now() {
    return new Date();
  }
}
