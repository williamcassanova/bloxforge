local P=game:GetService("Players")
local R=game:GetService("ReplicatedStorage")
local E=require(R:WaitForChild("Economy"))
local event=Instance.new("RemoteEvent",R)
event.Name="FarmAction"
local plots={}
P.PlayerAdded:Connect(function(p)
 p:SetAttribute("Coins",100)
 p:SetAttribute("Harvest",0)
end)
event.OnServerEvent:Connect(function(p,action)
 if action=="plant" and not plots[p] then
  local coins,ok=E.buy(p:GetAttribute("Coins"),10)
  if not ok then return end
  p:SetAttribute("Coins",coins)
  plots[p]="growing"
  task.delay(3,function() plots[p]="ready" end)
 elseif action=="harvest" and plots[p]=="ready" then
  plots[p]=nil
  p:SetAttribute("Harvest",p:GetAttribute("Harvest")+1)
  p:SetAttribute("Coins",p:GetAttribute("Coins")+25)
 end
end)
