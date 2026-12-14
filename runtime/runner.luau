local fs=require("@lune/fs")
local rb=require("@lune/roblox")
local mock=require("./mock")
local place=nil
if fs.isFile("/mnt/bfruntime/place.rbxl") then place=rb.deserializePlace(fs.readFile("/mnt/bfruntime/place.rbxl")) end
local runtime=mock.new(place)
runtime.run(fs.readFile("/mnt/bfruntime/test.luau"))
print("BF_RUNTIME_PASS; virtual time:",runtime.api.now(),"pending:",runtime.api.pending())
