from django.db import models


class Entry(models.Model):
    name = models.CharField(max_length=10, null=False)
    count = models.IntegerField(null=True)
    body = models.TextField(blank=True)
    note = "models.CharField(null=True)"
    # models.CharField(null=True)
