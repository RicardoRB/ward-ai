from django import forms


class EntryForm(forms.ModelForm):
    class Meta:
        model = Entry
        fields = ["name", "size"]


class PlainForm(forms.Form):
    class Meta:
        fields = "__all__"


class Helper(forms.ModelForm):
    note = "fields = '__all__'"
    # fields = "__all__"

    class Meta:
        fields = ("name",)
