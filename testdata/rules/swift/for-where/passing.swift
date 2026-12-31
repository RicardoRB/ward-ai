for user in users where user.id == 1 { }
for user in users {
  if let id = user.id { }
}
for user in users {
  if user.id == 1 { } else { }
}
for user in users {
  if user.id == 1 { }
  print(user)
}
for user in users {
  if user.id == 1 && user.age > 18 { }
}
for socket in sockets {
  socket.onClose { error in
    print(error)
    if error != nil { retry() }
  }
}
for parcel in parcels {
  if #available(iOS 17, *) { send(parcel) }
}
for parcel in parcels {
  if #unavailable(iOS 17) { post(parcel) }
}
