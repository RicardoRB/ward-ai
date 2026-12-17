from django.db import models


class Article(models.Model):
    STATES = ["draft", "live"]
    title = models.CharField(max_length=80)
    body = models.TextField()
    objects = models.Manager()

    class Meta:
        ordering = ["title"]

    def __str__(self):
        return self.title

    def save(self, *args, **kwargs):
        super().save(*args, **kwargs)

    def get_absolute_url(self):
        return "/"

    def publish(self):
        pass


class Plain:
    def helper(self):
        pass

    value = models.CharField()


# class Meta: appears in a comment
text = "def __str__(self): return 'x'"
