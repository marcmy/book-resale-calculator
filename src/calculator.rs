use crate::rates::RateData;
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Inputs {
    pub sell: String,
    pub percent: String,
    pub fixed: String,
    pub materials: String,
    pub weight: String,
    pub custom: bool,
    pub shipping: String,
    pub buy: String,
    pub target: String,
}
impl Default for Inputs {
    fn default() -> Self {
        Self {
            sell: "100.00".into(),
            percent: "15".into(),
            fixed: "1.80".into(),
            materials: "0.50".into(),
            weight: "1".into(),
            custom: false,
            shipping: "0".into(),
            buy: String::new(),
            target: "100".into(),
        }
    }
}
fn number(s: &str, fallback: f64) -> f64 {
    s.trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .unwrap_or(fallback)
        .max(0.0)
}
#[derive(Debug, Clone, PartialEq)]
pub struct ResultData {
    pub sell: f64,
    pub referral: f64,
    pub fixed: f64,
    pub materials: f64,
    pub weight: usize,
    pub shipping: f64,
    pub total: f64,
    pub net: f64,
    pub max_buy: f64,
    pub profit: Option<f64>,
    pub roi: Option<f64>,
}
pub fn calculate(i: &Inputs, rates: &RateData) -> ResultData {
    let sell = number(&i.sell, 100.0);
    let referral = sell * (number(&i.percent, 15.0) / 100.0);
    let fixed = number(&i.fixed, 1.8);
    let materials = number(&i.materials, 0.5);
    let weight = number(&i.weight, 0.0).ceil().min(rates.rates.len() as f64) as usize;
    let shipping = if i.custom {
        number(&i.shipping, 0.0)
    } else if weight == 0 {
        0.0
    } else {
        rates.rates[weight - 1]
    };
    let total = referral + fixed + materials + shipping;
    let net = sell - total;
    let max_buy = net / (1.0 + number(&i.target, 100.0) / 100.0);
    let buy = (!i.buy.is_empty()).then(|| number(&i.buy, 0.0));
    let profit = buy.map(|b| net - b);
    let roi = buy.filter(|&b| b > 0.0).map(|b| (net - b) / b * 100.0);
    ResultData {
        sell,
        referral,
        fixed,
        materials,
        weight,
        shipping,
        total,
        net,
        max_buy,
        profit,
        roi,
    }
}
fn grouped(value: f64, places: usize) -> String {
    // Intl.NumberFormat rounds the shortest decimal representation, not a
    // binary floating-point multiplication that can put 1.005 below the tie.
    let value = if value.is_finite() { value.abs() } else { 0.0 };
    let raw = value.to_string();
    let (whole, fraction) = raw.split_once('.').unwrap_or((&raw, ""));
    let mut digits = whole.as_bytes().to_vec();
    digits.extend(fraction.bytes().take(places));
    digits.resize(whole.len() + places, b'0');
    if fraction.as_bytes().get(places).is_some_and(|&c| c >= b'5') {
        let mut carry = true;
        for d in digits.iter_mut().rev() {
            if *d == b'9' {
                *d = b'0';
            } else {
                *d += 1;
                carry = false;
                break;
            }
        }
        if carry {
            digits.insert(0, b'1');
        }
    }
    let split = digits.len() - places;
    let mut out = String::new();
    for (idx, &c) in digits[..split].iter().enumerate() {
        if idx > 0 && (split - idx).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c as char);
    }
    if places > 0 {
        out.push('.');
        out.extend(digits[split..].iter().map(|&c| c as char));
    }
    out
}
pub fn money(value: f64) -> String {
    format!(
        "{}{}{}",
        if value.is_finite() && value.is_sign_negative() {
            "-"
        } else {
            ""
        },
        "$",
        grouped(value, 2)
    )
}
pub fn percent(value: Option<f64>) -> String {
    match value.filter(|n| n.is_finite()) {
        None => "N/A".into(),
        Some(n) => {
            let text = grouped(n, 1);
            format!(
                "{}{}%",
                if n.is_sign_negative() { "-" } else { "" },
                text.strip_suffix(".0").unwrap_or(&text)
            )
        }
    }
}
impl ResultData {
    pub fn summary(&self) -> String {
        format!(
            "Asking Price: {}\nReferral Fee: {}\nVariable Closing Fee: {}\nShipping Materials: {}\nShipping: {} ({} lb billable)\nTotal fees before buy cost: {}\nNet before buy cost: {}\nMax buy at target ROI: {}\nProfit after buy cost: {}\nROI after buy cost: {}",
            money(self.sell),
            money(self.referral),
            money(self.fixed),
            money(self.materials),
            money(self.shipping),
            self.weight,
            money(self.total),
            money(self.net),
            money(self.max_buy),
            self.profit.map(money).unwrap_or_else(|| "N/A".into()),
            percent(self.roi)
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_math() {
        let r = calculate(&Inputs::default(), &RateData::bundled());
        assert_eq!(
            money(r.net),
            money(100.0 - 15.0 - 1.8 - 0.5 - RateData::bundled().rates[0])
        );
        assert_eq!(r.profit, None);
        assert_eq!(r.roi, None);
    }
    #[test]
    fn custom_shipping_and_roi() {
        let i = Inputs {
            custom: true,
            shipping: "5.22".into(),
            buy: "20".into(),
            ..Default::default()
        };
        let r = calculate(&i, &RateData::bundled());
        assert_eq!(money(r.total), "$22.52");
        assert_eq!(money(r.net), "$77.48");
        assert_eq!(money(r.max_buy), "$38.74");
        assert_eq!(money(r.profit.unwrap()), "$57.48");
        assert_eq!(percent(r.roi), "287.4%");
    }
    #[test]
    fn weights_clamped_and_rounded() {
        let rates = RateData::bundled();
        for (w, n) in [
            ("2.1", 3),
            ("0", 0),
            ("-2", 0),
            ("1000", 70),
            ("", 0),
            ("NaN", 0),
        ] {
            let i = Inputs {
                weight: w.into(),
                ..Default::default()
            };
            let r = calculate(&i, &rates);
            assert_eq!(r.weight, n);
            assert_eq!(r.shipping, if n == 0 { 0.0 } else { rates.rates[n - 1] });
        }
    }
    #[test]
    fn no_buy_and_zero_buy_differ() {
        let r = calculate(
            &Inputs {
                buy: "0".into(),
                ..Default::default()
            },
            &RateData::bundled(),
        );
        assert_eq!(r.profit, Some(r.net));
        assert_eq!(r.roi, None);
    }
    #[test]
    fn negative_net_and_grouping() {
        let r = calculate(
            &Inputs {
                sell: "0".into(),
                ..Default::default()
            },
            &RateData::bundled(),
        );
        assert!(r.net < 0.0);
        assert!(r.max_buy < 0.0);
        assert_eq!(money(-12345.67), "-$12,345.67");
        assert_eq!(money(1.005), "$1.01");
        assert_eq!(money(999.995), "$1,000.00");
        assert_eq!(money(-1.005), "-$1.01");
        assert_eq!(percent(Some(12345.6)), "12,345.6%");
        assert!(r.summary().contains("Profit after buy cost: N/A"));
    }
}
