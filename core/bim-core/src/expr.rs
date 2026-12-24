//! Small sums for a family's formulas: numbers, names, + - * /, brackets, and min( , ) and max( , ).

/// Work out a formula. `value` gives the number a name stands for. The error says what is wrong, plainly.
pub fn eval(source: &str, value: &dyn Fn(&str) -> Option<f64>) -> Result<f64, String> {
    let mut p = Parser { chars: source.chars().collect(), at: 0, value };
    let out = p.sum()?;
    p.space();
    if p.at < p.chars.len() {
        return Err(format!("\"{}\" is not expected in \"{source}\".", p.chars[p.at]));
    }
    if !out.is_finite() {
        return Err(format!("\"{source}\" does not come to a number."));
    }
    Ok(out)
}

struct Parser<'a> {
    chars: Vec<char>,
    at: usize,
    value: &'a dyn Fn(&str) -> Option<f64>,
}

impl Parser<'_> {
    fn space(&mut self) {
        while self.chars.get(self.at).is_some_and(|c| c.is_whitespace()) {
            self.at += 1;
        }
    }

    fn take(&mut self, c: char) -> bool {
        self.space();
        let found = self.chars.get(self.at) == Some(&c);
        if found {
            self.at += 1;
        }
        found
    }

    fn sum(&mut self) -> Result<f64, String> {
        let mut out = self.product()?;
        loop {
            if self.take('+') {
                out += self.product()?;
            } else if self.take('-') {
                out -= self.product()?;
            } else {
                return Ok(out);
            }
        }
    }

    fn product(&mut self) -> Result<f64, String> {
        let mut out = self.atom()?;
        loop {
            if self.take('*') {
                out *= self.atom()?;
            } else if self.take('/') {
                let by = self.atom()?;
                if by == 0.0 {
                    return Err("A formula divides by zero.".into());
                }
                out /= by;
            } else {
                return Ok(out);
            }
        }
    }

    fn atom(&mut self) -> Result<f64, String> {
        if self.take('-') {
            return Ok(-self.atom()?);
        }
        if self.take('(') {
            let out = self.sum()?;
            return if self.take(')') { Ok(out) } else { Err("A bracket is not closed.".into()) };
        }
        self.space();
        let start = self.at;
        while self.chars.get(self.at).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
            self.at += 1;
        }
        if self.at > start {
            let text: String = self.chars[start..self.at].iter().collect();
            return text.parse().map_err(|_| format!("\"{text}\" is not a number."));
        }
        while self.chars.get(self.at).is_some_and(|c| c.is_alphanumeric() || *c == '_') {
            self.at += 1;
        }
        let name: String = self.chars[start..self.at].iter().collect();
        if name.is_empty() {
            return Err("A formula is missing a number or a name.".into());
        }
        if (name == "min" || name == "max") && self.take('(') {
            let a = self.sum()?;
            if !self.take(',') {
                return Err(format!("{name} takes two values, with a comma between."));
            }
            let b = self.sum()?;
            if !self.take(')') {
                return Err("A bracket is not closed.".into());
            }
            return Ok(if name == "min" { a.min(b) } else { a.max(b) });
        }
        (self.value)(&name).ok_or_else(|| format!("\"{name}\" is not one of this family's parameters."))
    }
}

#[cfg(test)]
mod tests {
    use super::eval;

    #[test]
    fn sums_follow_the_usual_order_and_names_stand_for_numbers() {
        let value = |name: &str| match name {
            "width" => Some(1200.0),
            "leg" => Some(50.0),
            _ => None,
        };
        assert_eq!(eval("1 + 2 * 3", &value), Ok(7.0));
        assert_eq!(eval("(width - 2 * leg) / 2", &value), Ok(550.0));
        assert_eq!(eval("-leg + max(width / 4, 400)", &value), Ok(350.0));
        assert_eq!(eval(" min( 3 , 2.5 ) ", &value), Ok(2.5));
        assert!(eval("width / 0", &value).is_err());
        assert!(eval("depth + 1", &value).unwrap_err().contains("depth"));
        assert!(eval("2 +", &value).is_err() && eval("(2", &value).is_err() && eval("2 3", &value).is_err());
    }
}
