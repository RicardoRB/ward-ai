from sqlalchemy.orm import declared_attr


def declared_attr_lookalike(function):
    return function


class Address(Base):
    @declared_attr
    def owner_id(self):
        return Column(ForeignKey("owner.id"))

    @declared_attr.directive
    def __tablename__(this):
        return "address"

    @declared_attr_lookalike
    def other(cls):
        return Column(Integer)
