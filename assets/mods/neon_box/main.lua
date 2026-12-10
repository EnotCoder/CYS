mod.log("Neon Box loaded")

mod.register_item({
  name = "neon_box",
  tab = "regular",
  category = "regular",
  width = 1,
  height = 1,
  texture = "textures/decor/neon_box.png",
  icon = "textures/icon_slots/neon_box.png",
  icon_width = 1.0,
  icon_height = 1.0,
  price = 75,
  frame = {0, 0},
  atlas = {1, 1},
  animated = false,
})

mod.on("object_placed", function(data, dt)
  if data.name == "neon_box" then
    mod.log("Neon Box placed")
  end
end)
