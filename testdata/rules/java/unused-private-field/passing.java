import javax.persistence.Embeddable;
class Fields {
  private static final long serialVersionUID = 1L;
  private int used;
  @Deprecated private int annotated;

  int read() {
    return used;
  }
}

@javax.persistence.Entity
class Account {
  private Long id;
  private String owner;
}

@Embeddable
class Address {
  private String street;
}

@jakarta.persistence.MappedSuperclass
abstract class Audited {
  private long version;
}
