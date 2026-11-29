//! MTEXT inline-format helpers shared by the crates above the geometry layer.

/// Strip MTEXT formatting codes to plain text with `\n` paragraph breaks.
/// Stacked fractions `\S1/2;` become `1/2`; `\~` is a space; braces are dropped.
pub fn plain_mtext(s: &str) -> String {
    formatted_mtext(s, 1.0).0
}

/// Approximate the unwrapped size of visible runs with scoped height and width changes.
pub fn mtext_size(s: &str, base: f64) -> (f64, f64) {
    formatted_mtext(s, base).1
}

fn formatted_mtext(s: &str, base: f64) -> (String, (f64, f64)) {
    let base = if base.is_finite() && base > 0.0 { base } else { 1.0 };
    let (mut height, mut factor) = (base, 1.0);
    let mut formats = Vec::new();
    let mut excess_groups = 0usize;
    let (mut width, mut max_width, mut line_height, mut total_height) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let visible_start = out.len();
        match c {
            '\\' => {
                let code = chars.get(i + 1).copied().unwrap_or(' ');
                match code {
                    'P' => {
                        out.push('\n');
                        i += 2;
                    }
                    'N' => {
                        out.push('\n');
                        i += 2;
                    }
                    '~' => {
                        out.push(' ');
                        i += 2;
                    }
                    '\\' | '{' | '}' => {
                        out.push(code);
                        i += 2;
                    }
                    'S' => {
                        // \Snum^den; \Snum/den; \Snum#den;
                        let mut j = i + 2;
                        let mut stack = String::new();
                        while let Some(&ch) = chars.get(j) {
                            if ch == ';' {
                                break;
                            }
                            stack.push(match ch {
                                '^' | '#' => '/',
                                c => c,
                            });
                            j += 1;
                        }
                        // "6\S1/2;" reads as "6 1/2".
                        if out.chars().last().is_some_and(|c| c.is_ascii_digit()) && stack.starts_with(|c: char| c.is_ascii_digit()) {
                            out.push(' ');
                        }
                        out.push_str(stack.trim_end_matches('/'));
                        i = j + 1;
                    }
                    'L' | 'l' | 'O' | 'o' | 'K' | 'k' => i += 2,
                    // `\U+XXXX`: a character by its Unicode code, as the layout reads it.
                    'U' if unicode_escape(&chars, i).is_some() => {
                        if let Some(u) = unicode_escape(&chars, i) {
                            out.push(u);
                        }
                        i += 7;
                    }
                    // Codes with an argument terminated by ';' (\f, \F, \H, \W, \Q, \T, \A, \C, \c, \p).
                    _ => {
                        let mut j = i + 2;
                        while let Some(&ch) = chars.get(j) {
                            if ch == ';' {
                                break;
                            }
                            j += 1;
                        }
                        if matches!(code, 'H' | 'W') {
                            let argument: String = chars.get(i + 2..j).unwrap_or_default().iter().collect();
                            let argument = argument.trim();
                            let relative = argument.strip_suffix(['x', 'X']);
                            if let Some(value) = relative.unwrap_or(argument).trim().parse::<f64>().ok().filter(|v| v.is_finite()) {
                                match code {
                                    'H' if value > 0.0 && value < 1e6 => {
                                        height = if relative.is_some() { height * value } else { value }.min(base * 1e3).max(base * 1e-3);
                                    }
                                    'W' if value > 0.01 && value < 100.0 => {
                                        factor = if relative.is_some() { (factor * value).clamp(0.01, 100.0) } else { value };
                                    }
                                    _ => {}
                                }
                            }
                        }
                        i = j + 1;
                    }
                }
            }
            '{' => {
                // Bound saved formats while keeping excess closing braces balanced.
                if formats.len() < 256 {
                    formats.push((height, factor));
                } else {
                    excess_groups += 1;
                }
                i += 1;
            }
            '}' => {
                if excess_groups > 0 {
                    excess_groups -= 1;
                } else if let Some(saved) = formats.pop() {
                    (height, factor) = saved;
                }
                i += 1;
            }
            '\r' => i += 1,
            _ => {
                out.push(c);
                i += 1;
            }
        }
        // Measure exactly the characters emitted by the shared plain-text walker.
        for ch in out.get(visible_start..).unwrap_or_default().chars() {
            if ch == '\n' {
                max_width = max_width.max(width);
                total_height += if line_height > 0.0 { line_height } else { height } * 1.66;
                width = 0.0;
                line_height = 0.0;
            } else {
                width += height * factor * 0.8;
                line_height = line_height.max(height);
            }
        }
    }
    (out, (max_width.max(width), total_height + if line_height > 0.0 { line_height } else { height } * 1.66))
}

/// The character of a `\U+XXXX` escape (four hex digits) starting at `chars[i]`.
pub fn unicode_escape(chars: &[char], i: usize) -> Option<char> {
    if chars.get(i) != Some(&'\\') || !matches!(chars.get(i + 1), Some('U' | 'u')) || chars.get(i + 2) != Some(&'+') {
        return None;
    }
    let hex: String = chars.get(i + 3..i + 7)?.iter().collect();
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    char::from_u32(u32::from_str_radix(&hex, 16).ok()?)
}
