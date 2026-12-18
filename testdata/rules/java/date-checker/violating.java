import java.util.Date;

class Dates {
  Date year() {
    return new Date(2020, 1, 15);
  }

  Date month() {
    return new Date(120, 12, 15);
  }

  Date day() {
    return new Date(120, 1, 0);
  }

  Date late() {
    return new Date(120, 1, 32, 10, 5);
  }
}
