local M={}
function M.buy(coins,price)
 if coins<price or price<=0 then return coins,false end
 return coins-price,true
end
return M
