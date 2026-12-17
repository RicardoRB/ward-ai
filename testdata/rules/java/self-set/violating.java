class Sample {
  void run(Holder holder) {
    holder.setName(holder.getName());
    holder.setActive(holder.isActive());
  }

  void own() {
    setSize(getSize());
  }

  void setSize(int size) {}

  int getSize() { return 0; }
}
