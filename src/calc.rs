pub fn evaluate(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Handle natural percentage queries like "15% of 4800" or "15% от 4800".
    let lower = trimmed.to_lowercase();
    for sep in ["% of ", "% от "] {
        if let Some(pos) = lower.find(sep) {
            let pct: f64 = lower[..pos].trim().parse().ok()?;
            let base = eval_expr(&lower[pos + sep.len()..])?;
            return format_number((pct / 100.0) * base);
        }
    }

    let has_math_hint = trimmed.chars().any(|c| "+-*/^()".contains(c))
        || lower.starts_with("sqrt(")
        || lower.starts_with("abs(")
        || lower.starts_with("sin(")
        || lower.starts_with("cos(");
    if !has_math_hint {
        return None;
    }

    let val = eval_expr(trimmed)?;
    format_number(val)
}

fn format_number(val: f64) -> Option<String> {
    if !val.is_finite() {
        return None;
    }
    let rounded = (val * 1_000_000_000.0).round() / 1_000_000_000.0;
    if (rounded.fract()).abs() < 1e-9 {
        Some(format!("{}", rounded as i64))
    } else {
        let s = format!("{:.6}", rounded);
        Some(s.trim_end_matches('0').trim_end_matches('.').to_string())
    }
}

fn eval_expr(input: &str) -> Option<f64> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return None;
    }
    let mut parser = Parser { tokens: &tokens, pos: 0 };
    let val = parser.parse_add_sub()?;
    if parser.pos == tokens.len() {
        Some(val)
    } else {
        None
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Pct(f64),
    Plus,
    Minus,
    Mul,
    Div,
    Pow,
    LParen,
    RParen,
    Ident(String),
}

fn tokenize(s: &str) -> Option<Vec<Tok>> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == '_') {
                i += 1;
            }
            let num_str: String = chars[start..i].iter().filter(|&&ch| ch != '_').collect();
            let val: f64 = num_str.parse().ok()?;
            if i < chars.len() && chars[i] == '%' {
                i += 1;
                out.push(Tok::Pct(val));
            } else {
                out.push(Tok::Num(val));
            }
            continue;
        }
        if c.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_alphabetic() {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect::<String>().to_lowercase();
            match ident.as_str() {
                "pi" => out.push(Tok::Num(std::f64::consts::PI)),
                "e" => out.push(Tok::Num(std::f64::consts::E)),
                "sqrt" | "abs" | "sin" | "cos" | "tan" | "ln" | "log" => out.push(Tok::Ident(ident)),
                _ => return None,
            }
            continue;
        }
        let tok = match c {
            '+' => Tok::Plus,
            '-' => Tok::Minus,
            '*' | '×' => Tok::Mul,
            '/' | '÷' => Tok::Div,
            '^' => Tok::Pow,
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            _ => return None,
        };
        out.push(tok);
        i += 1;
    }
    Some(out)
}

struct Parser<'a> {
    tokens: &'a [Tok],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.tokens.get(self.pos)?.clone();
        self.pos += 1;
        Some(t)
    }

    fn parse_add_sub(&mut self) -> Option<f64> {
        let mut lhs = self.parse_mul_div()?;
        loop {
            match self.peek() {
                Some(Tok::Plus) => {
                    self.next();
                    if let Some(Tok::Pct(p)) = self.peek().cloned() {
                        self.next();
                        lhs += lhs * (p / 100.0);
                    } else {
                        lhs += self.parse_mul_div()?;
                    }
                }
                Some(Tok::Minus) => {
                    self.next();
                    if let Some(Tok::Pct(p)) = self.peek().cloned() {
                        self.next();
                        lhs -= lhs * (p / 100.0);
                    } else {
                        lhs -= self.parse_mul_div()?;
                    }
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_mul_div(&mut self) -> Option<f64> {
        let mut lhs = self.parse_power()?;
        loop {
            match self.peek() {
                Some(Tok::Mul) => {
                    self.next();
                    lhs *= self.parse_power()?;
                }
                Some(Tok::Div) => {
                    self.next();
                    let rhs = self.parse_power()?;
                    if rhs.abs() < 1e-15 {
                        return None;
                    }
                    lhs /= rhs;
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_power(&mut self) -> Option<f64> {
        let base = self.parse_unary()?;
        if matches!(self.peek(), Some(Tok::Pow)) {
            self.next();
            let exp = self.parse_power()?;
            Some(base.powf(exp))
        } else {
            Some(base)
        }
    }

    fn parse_unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(Tok::Minus) => {
                self.next();
                Some(-self.parse_unary()?)
            }
            Some(Tok::Plus) => {
                self.next();
                self.parse_unary()
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Option<f64> {
        match self.next()? {
            Tok::Num(n) => Some(n),
            Tok::Pct(p) => Some(p / 100.0),
            Tok::LParen => {
                let inner = self.parse_add_sub()?;
                if !matches!(self.next(), Some(Tok::RParen)) {
                    return None;
                }
                Some(inner)
            }
            Tok::Ident(name) => {
                if !matches!(self.next(), Some(Tok::LParen)) {
                    return None;
                }
                let arg = self.parse_add_sub()?;
                if !matches!(self.next(), Some(Tok::RParen)) {
                    return None;
                }
                match name.as_str() {
                    "sqrt" => if arg >= 0.0 { Some(arg.sqrt()) } else { None },
                    "abs" => Some(arg.abs()),
                    "sin" => Some(arg.sin()),
                    "cos" => Some(arg.cos()),
                    "tan" => Some(arg.tan()),
                    "ln" => if arg > 0.0 { Some(arg.ln()) } else { None },
                    "log" => if arg > 0.0 { Some(arg.log10()) } else { None },
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::evaluate;

    #[test]
    fn evaluates_arithmetic_and_percentages() {
        assert_eq!(evaluate("2 + 2 * 5"), Some("12".to_string()));
        assert_eq!(evaluate("200 + 15%"), Some("230".to_string()));
        assert_eq!(evaluate("15% of 4800"), Some("720".to_string()));
        assert_eq!(evaluate("sqrt(144) + 3^2"), Some("21".to_string()));
        assert_eq!(evaluate("notes.txt"), None);
    }
}
