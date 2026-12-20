from flask_login import UserMixin
import flask_login


class Account(UserMixin, db.Model):
    @property
    def is_active(self):
        return self.enabled

    @property
    def is_authenticated(self):
        return True

    def get_id(self):
        return str(self.id)


class Guest(flask_login.AnonymousUserMixin):
    @property
    def is_anonymous(self):
        return True


class Staff(Account):
    @property
    def is_active(self):
        return True
