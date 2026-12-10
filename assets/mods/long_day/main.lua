mod.log("Long Day loaded")
mod.set_balance("day_cycle_secs", 432)
mod.set_balance("day_secs", 198)
mod.set_balance("night_start_secs", 216)
mod.set_balance("night_secs", 414)
mod.set_balance("fade_secs", 18)

mod.on("day_start", function(data, dt)
  mod.log("The working day begins")
end)

mod.on("night_start", function(data, dt)
  mod.log("Night falls over the shop")
end)
