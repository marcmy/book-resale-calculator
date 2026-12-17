const assert = require("node:assert");
const fs = require("node:fs");
const path = require("node:path");
const calculator = require("../script.js");
const updater = require("./update-usps-media-mail-rates.js");

function normalizeLineEndings(text) {
  return text.replace(/\r\n?/g, "\n");
}

async function main() {
  const input = {
    sellPrice: 100,
    feePercent: 15,
    fixedFee: 1.8,
    materialsFee: 0.5,
    billableWeight: 2,
    shippingMode: "media-mail",
    customShipping: 0,
    buyCost: "",
    targetRoi: 100
  };
  const sample = calculator.calculate(input);
  const currentTwoPoundRate = calculator.MEDIA_MAIL_RATES[1];
  const expectedTotalCosts =
    input.sellPrice * (input.feePercent / 100) +
    input.fixedFee +
    input.materialsFee +
    currentTwoPoundRate;

  assert.strictEqual(sample.billablePounds, 2);
  assert.strictEqual(sample.shippingCost, currentTwoPoundRate);
  assert.strictEqual(
    Number(sample.totalCosts.toFixed(2)),
    Number(expectedTotalCosts.toFixed(2))
  );
  assert.strictEqual(
    Number(sample.netBeforeBookCost.toFixed(2)),
    Number((input.sellPrice - expectedTotalCosts).toFixed(2))
  );

  const fixedShipping = calculator.calculate({
    ...input,
    shippingMode: "custom",
    customShipping: 5.22
  });
  assert.strictEqual(Number(fixedShipping.totalCosts.toFixed(2)), 22.52);
  assert.strictEqual(Number(fixedShipping.netBeforeBookCost.toFixed(2)), 77.48);

  const ratesJsonPath = path.join(__dirname, "..", "rates.json");
  const ratesJavaScriptPath = path.join(__dirname, "..", "rates.js");
  const ratesJsonText = fs.readFileSync(ratesJsonPath, "utf8");
  const rateData = JSON.parse(ratesJsonText);
  updater.validateRates(rateData.rates);
  assert.strictEqual(updater.dateKey("October 4, 2026"), "2026-10-04");
  assert.throws(() => updater.dateKey("February 30, 2026"), /Invalid USPS effective date/);
  assert.throws(() => updater.validateRates(rateData.rates.slice(0,-1)), /Expected 70/);
  for (const bad of [0, NaN, Infinity, 1000, 4.393]) {
    const rates = rateData.rates.slice(); rates[0]=bad;
    assert.throws(() => updater.validateRates(rates), /Invalid USPS/);
  }
  const decreasing = rateData.rates.slice(); decreasing[1]=decreasing[0]-0.01;
  assert.throws(() => updater.validateRates(decreasing), /Invalid USPS/);
  const rows = rateData.rates.map((rate,i) => "<tr><td>"+(i+1)+"</td><td><span>$"+rate.toFixed(2)+"</span></td></tr>");
  const table = body => '<div id="_c059"><h3>Media Mail</h3>'+body+'<h3>Library Mail</h3>';
  assert.deepStrictEqual(updater.extractRetailMediaMailRates(table(rows.join(""))),rateData.rates);
  assert.throws(() => updater.extractRetailMediaMailRates(table(rows.slice(0,-1).join(""))), /Missing Media Mail/);
  assert.throws(() => updater.extractRetailMediaMailRates(table(rows.join("")+rows[0])), /duplicate Media Mail/);

  assert.deepStrictEqual(rateData, calculator.RATE_DATA);
  assert.strictEqual(normalizeLineEndings("first\r\nsecond\r\n"), "first\nsecond\n");
  assert.strictEqual(
    updater.renderRatesJson(rateData),
    normalizeLineEndings(ratesJsonText)
  );
  assert.strictEqual(
    updater.renderRatesFile(rateData),
    normalizeLineEndings(fs.readFileSync(ratesJavaScriptPath, "utf8"))
  );

  const correctedRateData = {
    ...rateData,
    rates: rateData.rates.map((rate, index) => {
      return index === rateData.rates.length - 1 ? rate + 0.01 : rate;
    })
  };
  assert.strictEqual(calculator.setRateData(correctedRateData), true);
  assert.deepStrictEqual(calculator.RATE_DATA, correctedRateData);
  assert.strictEqual(calculator.setRateData(rateData), true);
  assert.strictEqual(calculator.setRateData(rateData), false);


  const roundedWeight = calculator.calculate({
    ...input,
    billableWeight: 2.1
  });
  assert.strictEqual(roundedWeight.billablePounds, 3);

  const html = fs.readFileSync(path.join(__dirname, "..", "index.html"), "utf8");

  assert.match(html, /name="billableWeight"/);
  assert.doesNotMatch(html, /name="weightOz"/);
  assert.doesNotMatch(html, /id="billable-weight"/);

  assert.strictEqual(
    updater.toText("<script>hidden</script><style>hidden</style><p>A &amp; B&nbsp; C &bull; D &#8226; E &#x2022;</p>"),
    "A & B C D E"
  );
  assert.strictEqual(
    updater.toText("<p>&amp;bull;</p>"),
    "&bull;"
  );

  console.log("calculation and USPS rate update checks passed");
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
