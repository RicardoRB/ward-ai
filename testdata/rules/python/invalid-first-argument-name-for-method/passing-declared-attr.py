import sqlalchemy.orm as orm
from sqlalchemy.ext.declarative import declared_attr as legacy_declared_attr
from sqlalchemy.orm import declared_attr


class Address(Base):
    @declared_attr
    def owner_id(cls):
        return Column(ForeignKey("owner.id"))

    @declared_attr.directive
    def __tablename__(cls):
        return cls.__name__.lower()

    @declared_attr.cascading
    def created_by(cls):
        return Column(Integer)

    @orm.declared_attr
    def updated_by(cls):
        return Column(Integer)

    @legacy_declared_attr
    def deleted_by(cls):
        return Column(Integer)

    def label(self):
        return self.owner_id
