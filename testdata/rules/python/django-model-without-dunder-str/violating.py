from django.db import models


class Entry(models.Model):
    name = models.CharField(max_length=10)


class Other(models.Model):
    class Meta:
        ordering = ["name"]
