//! Bounded decimal and integer step grids. Never silently snap invalid values.
use serde_json::{Number, Value};

// Decimal controls use at most six places and a magnitude of one million.
// A fixed grid avoids float remainder/rounding errors when checking steps.
const SCALE: i64 = 1_000_000;
const MAX_SCALED: i64 = 1_000_000 * SCALE;
const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

#[derive(Debug)]
pub(super) struct Grid {
    min: i64,
    max: i64,
    step: i64,
    decimal: bool,
}

fn scaled_decimal(n: &Number) -> Option<i64> {
    let repr = n.to_string();
    let (mantissa, exponent) = match repr.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i32>().ok()?),
        None => (repr.as_str(), 0),
    };
    let negative = mantissa.starts_with('-');
    let digits = mantissa.strip_prefix('-').unwrap_or(mantissa);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let coefficient = format!("{whole}{fraction}").parse::<i128>().ok()?;
    if coefficient == 0 {
        return Some(0);
    }
    let power = 6_i32
        .checked_add(exponent)?
        .checked_sub(i32::try_from(fraction.len()).ok()?)?;
    let factor = 10_i128.checked_pow(power.unsigned_abs())?;
    let scaled = if power >= 0 {
        coefficient.checked_mul(factor)?
    } else {
        if coefficient % factor != 0 {
            return None;
        }
        coefficient / factor
    };
    let signed = if negative { -scaled } else { scaled };
    let result = i64::try_from(signed).ok()?;
    (-MAX_SCALED..=MAX_SCALED)
        .contains(&result)
        .then_some(result)
}

fn integer(n: &Number) -> Option<i64> {
    // The future webview must also represent every accepted integer exactly.
    n.as_i64()
        .filter(|v| (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(v))
}

impl Grid {
    pub fn new(min: &Number, max: &Number, step: Option<&Number>, decimal: bool) -> Option<Self> {
        let parse = if decimal { scaled_decimal } else { integer };
        let min = parse(min)?;
        let max = parse(max)?;
        let step = match step {
            Some(n) => parse(n)?,
            None if decimal => SCALE,
            None => 1,
        };
        if min >= max || step <= 0 {
            return None;
        }
        // Widen arithmetic so future limits cannot introduce overflow.
        if i128::from(step) > i128::from(max) - i128::from(min) {
            return None;
        }
        Some(Self {
            min,
            max,
            step,
            decimal,
        })
    }

    pub fn integer_bounds(&self) -> Option<(i64, i64)> {
        (!self.decimal).then_some((self.min, self.max))
    }

    pub fn normalize(&self, value: &Value) -> Option<Value> {
        let n = value.as_number()?;
        let v = if self.decimal {
            scaled_decimal(n)?
        } else {
            integer(n)?
        };
        if !(self.min..=self.max).contains(&v)
            || (i128::from(v) - i128::from(self.min)) % i128::from(self.step) != 0
        {
            return None;
        }
        Some(if self.decimal {
            serde_json::json!(v as f64 / SCALE as f64)
        } else {
            Value::from(v)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exact_decimal_grid_and_exponents() {
        let grid = Grid::new(
            json!(-0.2).as_number().unwrap(),
            json!(0.5).as_number().unwrap(),
            json!(0.1).as_number(),
            true,
        )
        .unwrap();
        assert_eq!(grid.normalize(&json!(0.3)), Some(json!(0.3)));
        assert!(grid.normalize(&json!(0.31)).is_none());
        assert!(grid.normalize(&json!(0.500001)).is_none());
        assert!(scaled_decimal(json!(0.0000001).as_number().unwrap()).is_none());
        assert_eq!(scaled_decimal(json!(1e-6).as_number().unwrap()), Some(1));
        assert_eq!(
            scaled_decimal(json!(-1e6).as_number().unwrap()),
            Some(-MAX_SCALED)
        );
        assert!(scaled_decimal(json!(1e100).as_number().unwrap()).is_none());
    }

    #[test]
    fn integer_grid_handles_safe_bounds_without_overflow() {
        let grid = Grid::new(
            json!(-MAX_SAFE_INTEGER).as_number().unwrap(),
            json!(MAX_SAFE_INTEGER).as_number().unwrap(),
            json!(2).as_number(),
            false,
        )
        .unwrap();
        assert!(grid.normalize(&json!(-MAX_SAFE_INTEGER)).is_some());
        assert!(grid.normalize(&json!(MAX_SAFE_INTEGER)).is_some());
        assert_eq!(grid.normalize(&json!(1)), Some(json!(1)));
        assert!(grid.normalize(&json!(0)).is_none());
        assert!(integer(json!(MAX_SAFE_INTEGER + 1).as_number().unwrap()).is_none());
        assert!(grid.normalize(&json!(1.0)).is_none());
    }
}
