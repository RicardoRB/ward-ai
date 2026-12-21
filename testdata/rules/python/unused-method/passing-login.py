from flask_login import UserMixin


class Account(UserMixin, db.Model):
    def get_id(self):
        return str(self.id)

    def is_authenticated(self):
        return True
