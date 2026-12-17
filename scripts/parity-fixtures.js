// Cross-runtime parity oracle: the retained browser calculation engine.
const calculator = require("../script.js");
const baseline = {sell:"100.00", percent:"15", fixed:"1.80", materials:"0.50",
  weight:"1", custom:false, shipping:"0", buy:"", target:"100"};
const inputs = [];
for (let n=1;n<=70;n++) {
  inputs.push({...baseline,weight:String(n)});
  inputs.push({...baseline,weight:String(n-0.1),sell:"79.99",buy:"27.99",materials:"1"});
}
for (const changes of [
  {weight:"0"}, {weight:"-2"}, {weight:"1000"}, {weight:""},
  {sell:"",percent:"",fixed:"",materials:"",target:""},
  {sell:"0"}, {sell:"10",percent:"120"}, {buy:"0"}, {buy:"-1"},
  {buy:"100"}, {target:"0"}, {target:"200"}, {sell:"99999.99",buy:"500"},
  {custom:true,shipping:"5.22",buy:"20"}, {custom:true,shipping:"0"},
  {custom:true,shipping:"1.005",percent:"0",fixed:"0",materials:"0"},
  {sell:"invalid",buy:"invalid"}, {weight:"NaN"}, {buy:"  "}
]) inputs.push({...baseline,...changes});
const fixtures = inputs.map(i=>{
  const r = calculator.calculate({sellPrice:i.sell,feePercent:i.percent,fixedFee:i.fixed,
    materialsFee:i.materials,billableWeight:i.weight,shippingMode:i.custom?"custom":"media-mail",
    customShipping:i.shipping,buyCost:i.buy,targetRoi:i.target});
  return {inputs:i,summary:calculator.buildSummary(r)};
});
process.stdout.write(JSON.stringify(fixtures));
