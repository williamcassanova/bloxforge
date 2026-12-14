local P=game:GetService("Players")
local DS=game:GetService("DataStoreService"):GetDataStore("test")
local RS=game:GetService("ReplicatedStorage")
local event=Instance.new("RemoteEvent",RS)
event.Name="Buy"
local count=0
local conn=P.PlayerAdded:Connect(function(p) p:SetAttribute("Coins",100);count+=1 end)
local player=BF.player(42,"Farmer")
BF.assertEqual(count,1)
BF.assertEqual(player:GetAttribute("Coins"),100)
local changed=0
player:GetAttributeChangedSignal("Coins"):Connect(function() changed+=1 end)
event.OnServerEvent:Connect(function(p,item)
 if item=="seed" and p:GetAttribute("Coins")>=10 then p:SetAttribute("Coins",p:GetAttribute("Coins")-10) end
end)
BF.fireServer(event,player,"seed")
BF.fireServer(event,player,"invalid")
BF.assertEqual(player:GetAttribute("Coins"),90)
BF.assertEqual(changed,1)
DS:SetAsync("42",{coins=90})
local data=DS:GetAsync("42");data.coins=1
BF.assertEqual(DS:GetAsync("42").coins,90)
DS:UpdateAsync("42",function(v) v.coins+=15;return v end)
BF.assertEqual(DS:GetAsync("42").coins,105)
local grown=false
task.delay(2,function() grown=true end)
BF.advance(1)
BF.assertEqual(grown,false)
BF.advance(1)
BF.assertEqual(grown,true)
local v=Vector3.new(3,4,0)
BF.assertEqual(v.Magnitude,5)
local folder=Instance.new("Folder",workspace);folder.Name="Farm"
local plot=Instance.new("Part",folder);plot.Name="Plot"
BF.assertEqual(workspace:FindFirstChild("Plot",true),plot)
BF.assertEqual(plot:IsA("BasePart"),true)
BF.assertEqual(plot:IsDescendantOf(workspace),true)
conn:Disconnect()
BF.player(43)
BF.assertEqual(count,1)
print("PASS: events, attributes, remote purchase, datastore copy/update, virtual clock, vector math, hierarchy")
