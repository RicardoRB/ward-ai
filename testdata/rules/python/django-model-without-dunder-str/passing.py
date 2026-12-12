from django.db import models


class Entry(models.Model):
    name = models.CharField(max_length=10)

    def __str__(self):
        return self.name


class Base(models.Model):
    class Meta:
        abstract = True


class Child(Base, models.Model):
    pass


class Plain:
    note = "class Entry(models.Model)"
    # class Entry(models.Model):
