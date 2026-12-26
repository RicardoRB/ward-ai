from flask_login import UserMixin


class Account(UserMixin, db.Model):
    def get_id(self):
        return str(self.id)

    def export_row(self):
        return self.id


class Plain:
    def get_id(self):
        return 1


class Other(Base):
    def get_id(self):
        return 2
