from django.dispatch import receiver
import django.dispatch


@login_required
@receiver(post_save)
def handler(sender, **kwargs):
    pass


@cache
@django.dispatch.receiver(post_save, sender=Entry)
def other(sender, **kwargs):
    pass
