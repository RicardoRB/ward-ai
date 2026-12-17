from django.dispatch import receiver


@receiver(post_save)
@login_required
def handler(sender, **kwargs):
    pass


@login_required
def plain(request):
    note = "@receiver(post_save)"
    # @receiver(post_save)
    return note
