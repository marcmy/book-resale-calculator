const fs = require("node:fs");
const path = require("node:path");

const NOTICE_URL = "https://pe.usps.com/text/dmm300/notice123.htm";
const RATES_FILE = path.join(__dirname, "..", "rates.js");
const RATES_JSON_FILE = path.join(__dirname, "..", "rates.json");
const EXPECTED_MAX_WEIGHT = 70;
const HTML_ENTITIES = Object.freeze({
  amp: "&",
  apos: "'",
  bull: "\u2022",
  gt: ">",
  lt: "<",
  nbsp: " ",
  quot: '"'
});

async function main() {
  if (typeof fetch !== "function") {
    throw new Error("This updater requires Node.js 18 or newer.");
  }

  const response = await fetch(NOTICE_URL, { signal: AbortSignal.timeout(30000) });

  if (!response.ok) {
    throw new Error(`USPS Notice 123 request failed with HTTP ${response.status}.`);
  }

  const html = await response.text();
  const effectiveDate = extractEffectiveDate(html);
  // Notice 123 can be posted before its effective date. Never activate it early.
  const today = new Intl.DateTimeFormat("en-CA", {
    timeZone: "America/New_York", year: "numeric", month: "2-digit", day: "2-digit"
  }).format(new Date());
  const effective = dateKey(effectiveDate);
  if (effective > today) {
    console.log("USPS Notice 123 is not effective until " + effectiveDate + "; retaining current rates.");
    return;
  }
  if (fs.existsSync(RATES_JSON_FILE)) {
    const existing = JSON.parse(fs.readFileSync(RATES_JSON_FILE, "utf8"));
    if (effective < dateKey(existing.effectiveDate)) {
      throw new Error("Refusing to replace the existing USPS table with an older effective date.");
    }
  }
  const rates = extractRetailMediaMailRates(html);
  validateRates(rates);
  const nextFile = renderRatesFile({
    sourceUrl: NOTICE_URL,
    effectiveDate,
    rates
  });
  const nextJsonFile = renderRatesJson({
    sourceUrl: NOTICE_URL,
    effectiveDate,
    rates
  });
  const currentFile = fs.existsSync(RATES_FILE)
    ? fs.readFileSync(RATES_FILE, "utf8")
    : "";
  const currentJsonFile = fs.existsSync(RATES_JSON_FILE)
    ? fs.readFileSync(RATES_JSON_FILE, "utf8")
    : "";

  if (currentFile === nextFile && currentJsonFile === nextJsonFile) {
    console.log(`USPS Media Mail rates are already current: ${effectiveDate}.`);
    return;
  }

  fs.writeFileSync(RATES_FILE, nextFile, "utf8");
  fs.writeFileSync(RATES_JSON_FILE, nextJsonFile, "utf8");
  console.log(`Updated USPS Media Mail rates: ${effectiveDate}.`);
}

function dateKey(value) {
  const months = ["January","February","March","April","May","June","July","August","September","October","November","December"];
  const match = /^([A-Za-z]+) (\d{1,2}), (\d{4})$/.exec(value);
  if (!match || !months.includes(match[1])) throw new Error("Invalid USPS effective date");
  const day = Number(match[2]);
  const month = months.indexOf(match[1]);
  const year = Number(match[3]);
  const date = new Date(Date.UTC(year,month,day));
  if (date.getUTCFullYear() !== year || date.getUTCMonth() !== month || date.getUTCDate() !== day) {
    throw new Error("Invalid USPS effective date");
  }
  return date.toISOString().slice(0,10);
}

function validateRates(rates) {
  if (!Array.isArray(rates) || rates.length !== EXPECTED_MAX_WEIGHT) {
    throw new Error("Expected 70 USPS Media Mail rates.");
  }
  for (let i=0;i<rates.length;i++) {
    const r=rates[i];
    if (!Number.isFinite(r) || r<=0 || r>=1000 || Math.abs(r*100-Math.round(r*100))>=1e-7
        || (i>0 && r<rates[i-1])) {
      throw new Error("Invalid USPS Media Mail rate for " + (i+1) + " lb.");
    }
  }
}
function extractEffectiveDate(html) {
  const pageText = toText(html);
  const match = pageText.match(/Notice 123\s*[^\w]+\s*Effective\s+([A-Z][a-z]+\s+\d{1,2},\s+\d{4})/);

  if (!match) {
    throw new Error("Could not find the Notice 123 effective date.");
  }

  return match[1];
}

function extractRetailMediaMailRates(html) {
  const sectionStart = html.indexOf('<div id="_c059"');

  if (sectionStart === -1) {
    throw new Error("Could not find the retail Media Mail section.");
  }

  const mediaMailStart = html.indexOf("<h3>Media Mail", sectionStart);
  const libraryMailStart = html.indexOf("<h3>Library Mail", mediaMailStart);

  if (mediaMailStart === -1 || libraryMailStart === -1) {
    throw new Error("Could not isolate the retail Media Mail rate table.");
  }

  const mediaMailHtml = html.slice(mediaMailStart, libraryMailStart);
  const ratesByWeight = new Map();
  const rowPattern = /<tr>\s*<td>\s*(\d+)\s*<\/td>\s*<td>\s*<span\b[^>]*>\s*\$?([0-9]+(?:\.[0-9]+)?)\s*<\/span>\s*<\/td>\s*<\/tr>/gi;
  let match;

  while ((match = rowPattern.exec(mediaMailHtml))) {
    const weight = Number(match[1]);
    if (weight < 1 || weight > EXPECTED_MAX_WEIGHT || ratesByWeight.has(weight)) {
      throw new Error("Unexpected or duplicate Media Mail weight: " + weight);
    }
    ratesByWeight.set(weight, Number(match[2]));
  }

  const rates = [];

  for (let weight = 1; weight <= EXPECTED_MAX_WEIGHT; weight += 1) {
    if (!ratesByWeight.has(weight)) {
      throw new Error(`Missing Media Mail rate for ${weight} lb.`);
    }

    rates.push(ratesByWeight.get(weight));
  }

  return rates;
}

function decodeHtmlEntities(text) {
  return text.replace(
    /&(#(?:x[0-9a-f]+|\d+)|[a-z][a-z0-9]+);/gi,
    (match, entity) => {
      if (entity[0] !== "#") {
        const namedEntity = entity.toLowerCase();
        return Object.hasOwn(HTML_ENTITIES, namedEntity)
          ? HTML_ENTITIES[namedEntity]
          : match;
      }

      const isHex = entity[1].toLowerCase() === "x";
      const codePoint = Number.parseInt(entity.slice(isHex ? 2 : 1), isHex ? 16 : 10);

      if (
        !Number.isInteger(codePoint) ||
        codePoint < 0 ||
        codePoint > 0x10ffff ||
        (codePoint >= 0xd800 && codePoint <= 0xdfff)
      ) {
        return match;
      }

      return String.fromCodePoint(codePoint);
    }
  );
}

function toText(html) {
  const text = html
    .replace(/<script\b[^>]*>[\s\S]*?<\/script\b[^>]*>/gi, " ")
    .replace(/<style\b[^>]*>[\s\S]*?<\/style\b[^>]*>/gi, " ")
    .replace(/<[^>]+>/g, " ");

  return decodeHtmlEntities(text)
    .replace(/[\u00a0\u2022]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

function renderRatesFile(data) {
  const rateLines = [];

  for (let index = 0; index < data.rates.length; index += 10) {
    rateLines.push(
      "      " + data.rates.slice(index, index + 10).map((rate) => rate.toFixed(2)).join(", ")
    );
  }

  return `(function (root) {
  "use strict";

  var USPS_MEDIA_MAIL = {
    sourceUrl: ${JSON.stringify(data.sourceUrl)},
    effectiveDate: ${JSON.stringify(data.effectiveDate)},
    rates: [
${rateLines.join(",\n")}
    ]
  };

  root.USPS_MEDIA_MAIL = USPS_MEDIA_MAIL;

  if (typeof module !== "undefined") {
    module.exports = USPS_MEDIA_MAIL;
  }
})(typeof globalThis !== "undefined" ? globalThis : window);
`;
}

function renderRatesJson(data) {
  return JSON.stringify({
    sourceUrl: data.sourceUrl,
    effectiveDate: data.effectiveDate,
    rates: data.rates
  }, null, 2) + "\n";
}

if (require.main === module) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}

module.exports = {
  dateKey, validateRates, extractRetailMediaMailRates,
  decodeHtmlEntities,
  renderRatesFile,
  renderRatesJson,
  toText
};
