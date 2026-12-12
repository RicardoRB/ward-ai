from django.db import models


class Entry(models.Model):
    name = models.CharField(max_length=10, null=True)
    body = models.TextField(null=True, blank=True)
    slug = models.SlugField(null=True)
