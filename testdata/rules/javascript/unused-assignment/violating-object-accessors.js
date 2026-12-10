let stored = "";
export const box = {
  get text() {
    return stored;
  },
  set text(next) {
    let draft = next;
    draft = draft.trim();
    stored = next;
  },
};
