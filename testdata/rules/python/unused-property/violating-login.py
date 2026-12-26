from flask_login import UserMixin


class Account(UserMixin, db.Model):
    @property
    def is_active(self):
        return self.enabled

    @property
    def display_rank(self):
        return self.rank


class Plain:
    @property
    def is_active(self):
        return True


class Other(Base):
    @property
    def is_active(self):
        return False
