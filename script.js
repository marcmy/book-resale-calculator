(function () {
  "use strict";

  var root = typeof globalThis !== "undefined" ? globalThis : window;
  var EXPECTED_MEDIA_MAIL_RATES = 70;
  var MEDIA_MAIL_RATE_DATA = getRateData();
  var MEDIA_MAIL_RATES = MEDIA_MAIL_RATE_DATA.rates;
  var api;

  var DEFAULTS = {
    sellPrice: 100,
    feePercent: 15,
    fixedFee: 1.8,
    materialsFee: 0.5,
    billableWeight: 1,
    shippingMode: "media-mail",
    customShipping: 0,
    buyCost: null,
    targetRoi: 100
  };

  function getRateData() {
    var rateData = root.USPS_MEDIA_MAIL;

    if (!rateData && typeof require !== "undefined") {
      rateData = require("./rates.js");
    }

    if (!rateData || !Array.isArray(rateData.rates) || rateData.rates.length === 0) {
      throw new Error("USPS Media Mail rates are not available.");
    }

    return normalizeRateData(rateData);
  }

  function normalizeRateData(rateData) {
    if (
      !rateData ||
      typeof rateData !== "object" ||
      typeof rateData.sourceUrl !== "string" ||
      typeof rateData.effectiveDate !== "string" ||
      !Array.isArray(rateData.rates) ||
      rateData.rates.length !== EXPECTED_MEDIA_MAIL_RATES
    ) {
      throw new Error("USPS Media Mail rate data is invalid.");
    }

    var rates = rateData.rates.map(function (rate) {
      if (!Number.isFinite(rate) || rate <= 0) {
        throw new Error("USPS Media Mail rate data contains an invalid price.");
      }

      return rate;
    });

    return {
      sourceUrl: rateData.sourceUrl,
      effectiveDate: rateData.effectiveDate,
      rates: rates
    };
  }

  function sameRateData(left, right) {
    return left.sourceUrl === right.sourceUrl &&
      left.effectiveDate === right.effectiveDate &&
      left.rates.length === right.rates.length &&
      left.rates.every(function (rate, index) {
        return rate === right.rates[index];
      });
  }

  function setRateData(rateData) {
    var next = normalizeRateData(rateData);
    var currentTimestamp = new Date(MEDIA_MAIL_RATE_DATA.effectiveDate).getTime();
    var nextTimestamp = new Date(next.effectiveDate).getTime();

    if (!Number.isFinite(nextTimestamp)) {
      throw new Error("USPS Media Mail rate effective date is invalid.");
    }
    if (Number.isFinite(currentTimestamp) && nextTimestamp < currentTimestamp) {
      return false;
    }
    if (sameRateData(MEDIA_MAIL_RATE_DATA, next)) {
      return false;
    }

    MEDIA_MAIL_RATE_DATA = next;
    MEDIA_MAIL_RATES = next.rates;
    root.USPS_MEDIA_MAIL = next;

    if (api) {
      api.RATE_DATA = MEDIA_MAIL_RATE_DATA;
      api.MEDIA_MAIL_RATES = MEDIA_MAIL_RATES;
    }

    return true;
  }

  function money(value) {
    var normalized = Number.isFinite(value) ? value : 0;
    return new Intl.NumberFormat("en-US", {
      style: "currency",
      currency: "USD"
    }).format(normalized);
  }

  function percent(value) {
    if (!Number.isFinite(value)) {
      return "N/A";
    }

    return new Intl.NumberFormat("en-US", {
      maximumFractionDigits: 1
    }).format(value) + "%";
  }

  function formatEffectiveDate(value) {
    var date = new Date(value);

    if (Number.isNaN(date.getTime())) {
      return value || "Rates unavailable";
    }

    return new Intl.DateTimeFormat("en-US", {
      month: "short",
      day: "numeric",
      year: "numeric",
      timeZone: "UTC"
    }).format(date);
  }

  function getSavedThemeChoice() {
    try {
      return localStorage.getItem("bookResaleTheme") || "auto";
    } catch (error) {
      return "auto";
    }
  }

  function resolveTheme(choice) {
    var prefersDark = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches;

    return choice === "auto" ? (prefersDark ? "dark" : "light") : choice;
  }

  function applyThemeChoice(choice) {
    var normalizedChoice = choice === "light" || choice === "dark" ? choice : "auto";

    document.documentElement.dataset.themeChoice = normalizedChoice;
    document.documentElement.dataset.theme = resolveTheme(normalizedChoice);

    try {
      localStorage.setItem("bookResaleTheme", normalizedChoice);
    } catch (error) {
      // Theme preference still works for the current session if storage is unavailable.
    }
  }

  function initThemeControls() {
    var controls = Array.prototype.slice.call(document.querySelectorAll("input[name='theme']"));
    var savedChoice = getSavedThemeChoice();
    var systemPreference = window.matchMedia
      ? window.matchMedia("(prefers-color-scheme: dark)")
      : null;

    controls.forEach(function (control) {
      control.checked = control.value === savedChoice;
      control.addEventListener("change", function () {
        if (control.checked) {
          applyThemeChoice(control.value);
        }
      });
    });

    if (systemPreference && systemPreference.addEventListener) {
      systemPreference.addEventListener("change", function () {
        if (getSavedThemeChoice() === "auto") {
          applyThemeChoice("auto");
        }
      });
    }
  }

  function toNumber(value, fallback) {
    var number = Number.parseFloat(value);
    return Number.isFinite(number) ? number : fallback;
  }

  function clamp(value, min, max) {
    return Math.min(Math.max(value, min), max);
  }

  function getBillablePounds(billableWeight) {
    var pounds = Math.max(0, toNumber(billableWeight, 0));

    if (pounds <= 0) {
      return 0;
    }

    return clamp(Math.ceil(pounds), 1, MEDIA_MAIL_RATES.length);
  }

  function getMediaMailCost(billablePounds) {
    if (billablePounds <= 0) {
      return 0;
    }

    return MEDIA_MAIL_RATES[clamp(billablePounds, 1, MEDIA_MAIL_RATES.length) - 1];
  }

  function calculate(values) {
    var sellPrice = Math.max(0, toNumber(values.sellPrice, DEFAULTS.sellPrice));
    var feePercent = Math.max(0, toNumber(values.feePercent, DEFAULTS.feePercent));
    var fixedFee = Math.max(0, toNumber(values.fixedFee, DEFAULTS.fixedFee));
    var materialsFee = Math.max(0, toNumber(values.materialsFee, DEFAULTS.materialsFee));
    var targetRoi = Math.max(0, toNumber(values.targetRoi, DEFAULTS.targetRoi));
    var buyCost = values.buyCost === "" || values.buyCost === null || values.buyCost === undefined
      ? null
      : Math.max(0, toNumber(values.buyCost, 0));
    var billablePounds = getBillablePounds(values.billableWeight);
    var customShipping = Math.max(0, toNumber(values.customShipping, DEFAULTS.customShipping));
    var shippingCost = values.shippingMode === "custom"
      ? customShipping
      : getMediaMailCost(billablePounds);
    var percentageFee = sellPrice * (feePercent / 100);
    var totalCosts = percentageFee + fixedFee + materialsFee + shippingCost;
    var netBeforeBookCost = sellPrice - totalCosts;
    var targetBuyPrice = netBeforeBookCost / (1 + targetRoi / 100);
    var profit = buyCost === null ? null : netBeforeBookCost - buyCost;
    var roi = buyCost && buyCost > 0 ? (profit / buyCost) * 100 : null;

    return {
      sellPrice: sellPrice,
      feePercent: feePercent,
      fixedFee: fixedFee,
      materialsFee: materialsFee,
      targetRoi: targetRoi,
      buyCost: buyCost,
      billablePounds: billablePounds,
      shippingCost: shippingCost,
      percentageFee: percentageFee,
      totalCosts: totalCosts,
      netBeforeBookCost: netBeforeBookCost,
      targetBuyPrice: targetBuyPrice,
      breakEvenBuyPrice: netBeforeBookCost,
      profit: profit,
      roi: roi
    };
  }

  function formValues(form) {
    var data = new FormData(form);
    return {
      sellPrice: data.get("sellPrice"),
      feePercent: data.get("feePercent"),
      fixedFee: data.get("fixedFee"),
      materialsFee: data.get("materialsFee"),
      billableWeight: data.get("billableWeight"),
      shippingMode: data.get("shippingMode"),
      customShipping: data.get("customShipping"),
      buyCost: data.get("buyCost"),
      targetRoi: data.get("targetRoi")
    };
  }

  function setTone(element, value) {
    element.classList.toggle("is-negative", Number.isFinite(value) && value < 0);
    element.classList.toggle("is-warn", Number.isFinite(value) && value === 0);
  }

  function buildSummary(result) {
    var profitText = result.profit === null ? "N/A" : money(result.profit);

    return [
      "Asking Price: " + money(result.sellPrice),
      "Referral Fee: " + money(result.percentageFee),
      "Variable Closing Fee: " + money(result.fixedFee),
      "Shipping Materials: " + money(result.materialsFee),
      "Shipping: " + money(result.shippingCost) + " (" + result.billablePounds + " lb billable)",
      "Total fees before buy cost: " + money(result.totalCosts),
      "Net before buy cost: " + money(result.netBeforeBookCost),
      "Max buy at target ROI: " + money(result.targetBuyPrice),
      "Profit after buy cost: " + profitText,
      "ROI after buy cost: " + percent(result.roi)
    ].join("\n");
  }

  function init() {
    initThemeControls();

    var form = document.getElementById("calculator-form");
    var customShipping = document.querySelector("[data-custom-shipping]");
    var output = {
      netValue: document.getElementById("net-value"),
      targetBuy: document.getElementById("target-buy"),
      totalCosts: document.getElementById("total-costs"),
      profit: document.getElementById("profit-value"),
      roi: document.getElementById("roi-value"),
      percentageFee: document.getElementById("percentage-fee"),
      fixedFee: document.getElementById("fixed-fee-output"),
      materialsFee: document.getElementById("materials-fee-output"),
      shippingCost: document.getElementById("shipping-cost"),
      mediaMailEffective: document.querySelector("[data-media-mail-effective]"),
      copyButton: document.getElementById("copy-summary")
    };
    var lastResult = calculate(DEFAULTS);

    function render() {
      var values = formValues(form);
      var result = calculate(values);
      lastResult = result;

      customShipping.hidden = values.shippingMode !== "custom";

      output.netValue.value = money(result.netBeforeBookCost);
      output.netValue.textContent = money(result.netBeforeBookCost);
      output.targetBuy.textContent = money(result.targetBuyPrice);
      output.totalCosts.textContent = money(result.totalCosts);
      output.profit.textContent = values.buyCost === "" ? "N/A" : money(result.profit);
      output.roi.textContent = percent(result.roi);
      output.percentageFee.textContent = money(result.percentageFee);
      output.fixedFee.textContent = money(result.fixedFee);
      output.materialsFee.textContent = money(result.materialsFee);
      output.shippingCost.textContent = money(result.shippingCost);
      if (output.mediaMailEffective) {
        output.mediaMailEffective.textContent = formatEffectiveDate(MEDIA_MAIL_RATE_DATA.effectiveDate);
      }

      setTone(output.netValue, result.netBeforeBookCost);
      setTone(output.targetBuy, result.targetBuyPrice);
      setTone(output.profit, values.buyCost === "" ? NaN : result.profit);
    }

    function applyRateData(rateData) {
      try {
        if (setRateData(rateData)) {
          render();
        }
      } catch (error) {
        console.warn("Ignored invalid USPS rate update:", error.message);
      }
    }

    form.addEventListener("input", render);
    form.addEventListener("change", render);
    form.addEventListener("reset", function () {
      window.setTimeout(render, 0);
    });

    output.copyButton.addEventListener("click", function () {
      var summary = buildSummary(lastResult);

      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(summary).then(function () {
          output.copyButton.textContent = "Copied";
          window.setTimeout(function () {
            output.copyButton.textContent = "Copy summary";
          }, 1200);
        });
      }
    });

    render();

    if (root.uspsRates) {
      root.uspsRates.onUpdated(applyRateData);
      root.uspsRates.getCurrent().then(applyRateData).catch(function (error) {
        console.warn("Could not load cached USPS rates:", error.message);
      });
    }
  }

  api = {
    RATE_DATA: MEDIA_MAIL_RATE_DATA,
    MEDIA_MAIL_RATES: MEDIA_MAIL_RATES,
    calculate: calculate,
    buildSummary: buildSummary,
    getBillablePounds: getBillablePounds,
    getMediaMailCost: getMediaMailCost,
    setRateData: setRateData
  };

  if (typeof window !== "undefined") {
    window.BookResaleCalculator = api;
    window.BookMarginCalculator = api;
    window.addEventListener("DOMContentLoaded", init);
  }

  if (typeof module !== "undefined") {
    module.exports = api;
  }
})();
