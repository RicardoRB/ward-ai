class Sample {
  void run(Holder holder, Holder other) {
    holder.setName(other.getName());
    holder.setName(holder.getTitle());
    holder.setName(holder.getName().trim());
    holder.setName("holder.getName()");
  }

  // holder.setName(holder.getName());
}
