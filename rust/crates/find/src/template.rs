//! What a match becomes: `$1` stands for the first group of the expression, and `\\$` for a dollar sign
//! (Swift: NSRegularExpression.replacementString).

/// `count` says how many groups there are, with the whole match as the first one.
pub fn fill<'a>(template: &str, count: usize, group: impl Fn(usize) -> Option<&'a str>) -> String {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template.chars().peekable();
    while let Some(sign) = rest.next() {
        match sign {
            '\\' => filled.extend(rest.next()),
            '$' => {
                let digit = |char: &char| char.to_digit(10).map(|digit| digit as usize);
                let Some(mut number) = rest.peek().and_then(digit) else {
                    filled.push(sign);
                    continue;
                };
                rest.next();
                // As many digits as there are groups for: `$12` is the first group and a 2 if there are only nine.
                while let Some(longer) = rest.peek().and_then(digit).map(|digit| number * 10 + digit)
                    && longer < count
                {
                    number = longer;
                    rest.next();
                }
                filled.push_str(group(number).unwrap_or_default());
            }
            _ => filled.push(sign),
        }
    }
    filled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_are_numbers_behind_a_dollar_sign() {
        let groups = ["whole", "one", "two"];
        let filled = |template| fill(template, groups.len(), |number| groups.get(number).copied());
        assert_eq!(filled("$2-$1 ($0)"), "two-one (whole)");
        assert_eq!(filled("$12, $7."), "one2, .", "there is no twelfth group, and no seventh");
        assert_eq!(filled(r"\$1 costs 5 $, \\"), r"$1 costs 5 $, \");
    }
}
