mod.log("Long Day loaded")
mod.set_balance("day_cycle_secs", 432)
mod.set_balance("day_start_secs", 54)
mod.set_balance("night_start_secs", 324)
mod.set_balance("fade_secs", 18)

mod.on("day_start", function(data, dt)
  mod.log("The working day begins")
end)

mod.on("night_start", function(data, dt)
  mod.log("Night falls over the shop")
end)
