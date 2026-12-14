-- BLOXFORGE deterministic, single-process Roblox gameplay test adapter.
local rb = require("@lune/roblox")
local luau = require("@lune/luau")
local M = {}
function M.new(place)
 local now, serial = 0, 0
 local queue, stores, logs, modules, loading = {}, {}, {}, {}, {}
 local errors = {}
 local function enqueue(co, delay, ...)
  assert(#queue < 10000, "scheduler queue limit")
  serial += 1
  table.insert(queue,{co=co, due=now+delay, id=serial,args=table.pack(...)})
 end
 local function delayValue(n)
  n = n or 0
  assert(type(n)=="number" and n==n and n>=0 and n<math.huge,"invalid delay")
  return n
 end
 local function resume(co,...)
  local ok,wait = coroutine.resume(co,...)
  if not ok then error(debug.traceback(co,tostring(wait)),0) end
  if coroutine.status(co) ~= "dead" then
   assert(type(wait)=="table" and wait.kind=="wait","unsupported coroutine yield")
   enqueue(co,wait.delay,wait.delay)
  end
 end
 local taskMock = {}
 function taskMock.spawn(f,...)
  local co=type(f)=="thread" and f or coroutine.create(f)
  resume(co,...)
  return co
 end
 function taskMock.defer(f,...)
  local co=type(f)=="thread" and f or coroutine.create(f)
  enqueue(co,0,...)
  return co
 end
 function taskMock.delay(t,f,...)
  local co=type(f)=="thread" and f or coroutine.create(f)
  enqueue(co,delayValue(t),...)
  return co
 end
 function taskMock.wait(t)
  return coroutine.yield({kind="wait",delay=math.max(1/60,delayValue(t))})
 end
 local function signal()
  local listeners={}
  local s={}
  function s:Connect(f)
   assert(type(f)=="function","Connect expects function")
   local c={Connected=true}
   function c:Disconnect() self.Connected=false end
   table.insert(listeners,{f=f,c=c})
   return c
  end
  function s:Once(f)
   local c
   c=self:Connect(function(...) c:Disconnect();f(...) end)
   return c
  end
  function s:Fire(...)
   local snapshot=table.clone(listeners)
   for _,entry in snapshot do
    if entry.c.Connected then taskMock.spawn(entry.f,...) end
   end
  end
  return s
 end
 local methods={}
 local meta={}
 local objects={}
 local function isObject(o) return type(o)=="table" and objects[o]==true end
 local function reparent(o,p)
  assert(p==nil or isObject(p),"Parent must be an instance or nil")
  assert(not rawget(o,"_destroyed"),"destroyed instance")
  local walk=p
  while walk do assert(walk~=o,"cyclic parenting");walk=rawget(walk,"_parent") end
  local old=rawget(o,"_parent")
  if old==p then return end
  if old then
   local list=rawget(old,"_children");local i=table.find(list,o)
   if i then table.remove(list,i) end
  end
  rawset(o,"_parent",p)
  if p then table.insert(rawget(p,"_children"),o) end
  if old then old.ChildRemoved:Fire(o) end
  if p then p.ChildAdded:Fire(o) end
  o.Changed:Fire("Parent")
 end
 function meta.__index(o,k)
  if k=="Parent" then return rawget(o,"_parent") end
  if methods[k] then return methods[k] end
  local props=rawget(o,"_props")
  if props[k]~=nil then return props[k] end
  for _,c in rawget(o,"_children") do if c.Name==k then return c end end
  return nil
 end
 function meta.__newindex(o,k,v)
  if k=="Parent" then reparent(o,v);return end
  assert(k~="ClassName","ClassName is read-only")
  local props=rawget(o,"_props")
  local old=props[k];props[k]=v
  if old~=v then
   local sig=rawget(o,"_propertySignals")[k]
   if sig then sig:Fire() end
   o.Changed:Fire(k)
  end
 end
 function meta.__tostring(o) return o.Name end
 local function create(class,parent)
  assert(type(class)=="string" and #class<100,"invalid class")
  local p={Name=class,ClassName=class,Changed=signal(),ChildAdded=signal(),ChildRemoved=signal()}
  if class=="Part" or class=="MeshPart" then
   p.Position=rb.Vector3.zero;p.Size=rb.Vector3.new(4,1,2);p.CFrame=rb.CFrame.identity
   p.Anchored=false;p.CanCollide=true
  elseif class=="RemoteEvent" then
   p.OnServerEvent=signal();p.OnClientEvent=signal()
  elseif class=="BindableEvent" then p.Event=signal()
  elseif class=="IntValue" or class=="NumberValue" then p.Value=0
  elseif class=="StringValue" then p.Value=""
  elseif class=="BoolValue" then p.Value=false end
  local o=setmetatable({_props=p,_children={},_attributes={},_attributeSignals={},_propertySignals={}},meta)
  objects[o]=true
  if parent then o.Parent=parent end
  return o
 end
 function methods:GetChildren() return table.clone(rawget(self,"_children")) end
 function methods:GetDescendants()
  local out={}
  local function visit(o) for _,c in o:GetChildren() do table.insert(out,c);visit(c) end end
  visit(self);return out
 end
 function methods:FindFirstChild(n,recursive)
  for _,c in self:GetChildren() do if c.Name==n then return c end end
  if recursive then for _,c in self:GetChildren() do local r=c:FindFirstChild(n,true);if r then return r end end end
  return nil
 end
 function methods:WaitForChild(n)
  local r=self:FindFirstChild(n)
  assert(r,"mock WaitForChild cannot wait for missing child: "..n);return r
 end
 function methods:IsA(c)
  if self.ClassName==c or c=="Instance" then return true end
  if c=="BasePart" then return table.find({"Part","MeshPart","WedgePart","SpawnLocation"},self.ClassName)~=nil end
  if c=="LuaSourceContainer" then return table.find({"Script","LocalScript","ModuleScript"},self.ClassName)~=nil end
  if c=="ValueBase" then return table.find({"IntValue","NumberValue","StringValue","BoolValue"},self.ClassName)~=nil end
  return false
 end
 function methods:FindFirstChildOfClass(c)
  for _,o in self:GetChildren() do if o.ClassName==c then return o end end
  return nil
 end
 function methods:FindFirstChildWhichIsA(c,recursive)
  local list=recursive and self:GetDescendants() or self:GetChildren()
  for _,o in list do if o:IsA(c) then return o end end
  return nil
 end
 function methods:GetFullName()
  local p=self.Parent
  if not p or p.ClassName=="DataModel" then return self.Name end
  return p:GetFullName().."."..self.Name
 end
 function methods:IsDescendantOf(ancestor)
  local p=self.Parent
  while p do if p==ancestor then return true end;p=p.Parent end
  return false
 end
 function methods:GetAttribute(k) return rawget(self,"_attributes")[k] end
 function methods:GetAttributes() return table.clone(rawget(self,"_attributes")) end
 function methods:SetAttribute(k,v)
  local attrs=rawget(self,"_attributes")
  if attrs[k]==v then return end
  attrs[k]=v;local sig=rawget(self,"_attributeSignals")[k];if sig then sig:Fire() end
 end
 function methods:GetAttributeChangedSignal(k)
  local a=rawget(self,"_attributeSignals");if not a[k] then a[k]=signal() end;return a[k]
 end
 function methods:GetPropertyChangedSignal(k)
  local a=rawget(self,"_propertySignals");if not a[k] then a[k]=signal() end;return a[k]
 end
 function methods:Destroy()
  for _,c in self:GetChildren() do c:Destroy() end
  self.Parent=nil;rawset(self,"_destroyed",true)
 end
 function methods:Clone()
  local o=create(self.ClassName)
  for k,v in rawget(self,"_props") do
   if k~="ClassName" and not (type(v)=="table" and v.Connect) then o[k]=v end
  end
  for k,v in self:GetAttributes() do o:SetAttribute(k,v) end
  for _,c in self:GetChildren() do c:Clone().Parent=o end
  return o
 end
 function methods:Fire(...) assert(self.ClassName=="BindableEvent");self.Event:Fire(...) end
 function methods:FireClient(player,...) assert(self.ClassName=="RemoteEvent");self.OnClientEvent:Fire(...) end
 function methods:FireAllClients(...) assert(self.ClassName=="RemoteEvent");self.OnClientEvent:Fire(...) end
 local game=create("DataModel");game.Name="Game"
 local services={}
 local allowed={"Workspace","Players","ReplicatedStorage","ServerScriptService","ServerStorage","StarterGui","StarterPack","StarterPlayer","Lighting","RunService","DataStoreService","TweenService","CollectionService","SoundService"}
 for _,n in allowed do
  local o=create(n,game);services[n]=o
 end
 function methods:GetService(n)
  assert(self==game,"GetService requires game");assert(services[n],"unsupported service: "..tostring(n));return services[n]
 end
 local players=services.Players
 players.PlayerAdded=signal();players.PlayerRemoving=signal()
 function methods:GetPlayers() assert(self==players);return self:GetChildren() end
 function methods:GetPlayerByUserId(id)
  for _,p in players:GetChildren() do if p.UserId==id then return p end end
  return nil
 end
 local run=services.RunService
 run.Heartbeat=signal();run.Stepped=signal()
 function methods:IsServer() return true end
 function methods:IsClient() return false end
 function methods:IsStudio() return true end
 local function copy(v,seen,depth)
  if type(v)~="table" then assert(v==nil or type(v)=="boolean" or type(v)=="string" or (type(v)=="number" and v==v and math.abs(v)<math.huge),"invalid datastore value");return v end
  assert(not isObject(v),"instances cannot be stored")
  seen=seen or {};depth=depth or 0
  assert(not seen[v] and depth<40,"datastore cycle or depth");seen[v]=true
  local t={}
  for k,x in v do assert(type(k)=="string" or type(k)=="number","invalid datastore key");t[k]=copy(x,seen,depth+1) end
  seen[v]=nil;return t
 end
 function methods:GetDataStore(n,scope)
  assert(self==services.DataStoreService and type(n)=="string")
  local id=n.."\0"..(scope or "global")
  if not stores[id] then stores[id]={} end
  local data=stores[id]
  local ds={}
  function ds:GetAsync(k) assert(type(k)=="string");return copy(data[k]) end
  function ds:SetAsync(k,v) assert(type(k)=="string" and v~=nil);data[k]=copy(v) end
  function ds:RemoveAsync(k) local old=self:GetAsync(k);data[k]=nil;return old end
  function ds:UpdateAsync(k,fn)
   local x=fn(self:GetAsync(k));if x~=nil then self:SetAsync(k,x) end;return copy(x)
  end
  function ds:IncrementAsync(k,by) return self:UpdateAsync(k,function(v) return (v or 0)+(by or 1) end) end
  return ds
 end
 local tags={}
 function methods:AddTag(o,t) assert(self==services.CollectionService and isObject(o));tags[t]=tags[t] or {};tags[t][o]=true end
 function methods:HasTag(o,t) return tags[t]~=nil and tags[t][o]==true end
 function methods:RemoveTag(o,t) if tags[t] then tags[t][o]=nil end end
 function methods:GetTagged(t) local out={};for o in tags[t] or {} do if not rawget(o,"_destroyed") then table.insert(out,o) end end;return out end
 -- Import a place snapshot. The mock intentionally supports a subset of reflected properties.
 local function transfer(src,parent)
  local class=src.ClassName
  local dst=parent==game and services[class] or create(class,parent)
  dst.Name=src.Name
  for _,k in {"Source","Value","Position","Size","CFrame","Anchored","CanCollide","Transparency","Text","Enabled","Disabled","ClockTime","WalkSpeed","Health","UserId"} do
   local ok,val=pcall(function() return src[k] end)
   if ok and val~=nil then dst[k]=val end
  end
  local ok,attrs=pcall(function() return src:GetAttributes() end)
  if ok then for k,val in attrs do dst:SetAttribute(k,val) end end
  for _,c in src:GetChildren() do transfer(c,dst) end
 end
 if place then for _,c in place:GetChildren() do transfer(c,game) end end
 local api={}
 local function load(source,scriptObj)
  local env={
   game=game,workspace=services.Workspace,script=scriptObj,Instance={new=create},
   Vector3=rb.Vector3,Vector2=rb.Vector2,CFrame=rb.CFrame,Color3=rb.Color3,
   UDim=rb.UDim,UDim2=rb.UDim2,Enum=rb.Enum,
   task=taskMock,wait=taskMock.wait,spawn=taskMock.spawn,
   tick=function() return now end,time=function() return now end,
   assert=assert,error=error,pcall=pcall,xpcall=xpcall,
   ipairs=ipairs,pairs=pairs,next=next,select=select,unpack=table.unpack,
   type=type,typeof=function(o) return isObject(o) and "Instance" or typeof(o) end,
   tostring=tostring,tonumber=tonumber,rawequal=rawequal,
   math=math,string=string,table=table,utf8=utf8,bit32=bit32,coroutine=coroutine,
   print=function(...) print(...) end,warn=function(...) print("WARN",...) end,
   BF=api,
  }
  env.require=function(obj)
   assert(isObject(obj) and obj.ClassName=="ModuleScript","only local ModuleScript require supported")
   if modules[obj]~=nil then return modules[obj] end
   assert(not loading[obj],"circular require");loading[obj]=true
   local ok,result=pcall(function() return load(obj.Source,obj)() end)
   loading[obj]=nil
   assert(ok,result);assert(result~=nil,"module must return non-nil")
   modules[obj]=result;return result
  end
  return luau.load(source,{environment=env,injectGlobals=false,debugName=scriptObj and scriptObj:GetFullName() or "BFTest"})
 end
 function api.player(id,name)
  assert(type(id)=="number" and not players:GetPlayerByUserId(id),"duplicate player")
  local p=create("Player");p.UserId=id;p.Name=name or ("Player"..id)
  create("Backpack",p);p.Parent=players;players.PlayerAdded:Fire(p);return p
 end
 function api.removePlayer(p) players.PlayerRemoving:Fire(p);p:Destroy() end
 function api.fireServer(remote,p,...) assert(remote.ClassName=="RemoteEvent" and p.Parent==players);remote.OnServerEvent:Fire(p,...) end
 function api.advance(seconds)
  seconds=delayValue(seconds);assert(seconds<=30,"advance max 30 seconds")
  local target=now+seconds;local processed=0
  while #queue>0 do
   table.sort(queue,function(a,b) return a.due==b.due and a.id<b.id or a.due<b.due end)
   if queue[1].due>target+1e-9 then break end
   local j=table.remove(queue,1);now=j.due;processed+=1;assert(processed<=10000,"scheduler step budget")
   resume(j.co,table.unpack(j.args,1,j.args.n))
  end
  now=target;run.Stepped:Fire(now,seconds);run.Heartbeat:Fire(seconds)
  return processed
 end
 function api.start(path)
  local o=game
  for n in string.gmatch(path,"[^/]+") do o=o:WaitForChild(n) end
  assert(o.ClassName=="Script" or o.ClassName=="LocalScript","expected script")
  taskMock.spawn(load(o.Source,o))
 end
 function api.now() return now end
 function api.assertEqual(a,b,msg) assert(a==b,msg or (tostring(a).." ~= "..tostring(b))) end
 function api.pending() return #queue end
 return {run=function(source) return load(source,nil)() end,api=api}
end
return M
