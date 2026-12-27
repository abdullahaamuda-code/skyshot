//! Date fields. Browsers split them into a box each for day, month and year, in the order the
//! country uses, and drop anything else that's typed. So a date is read here and typed box by box.

use crate::eyes::El;

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    Day,
    Month,
    Year,
}

/// Which box this is, and the name of the field it belongs to.
pub fn part(el: &El) -> Option<(Part, &str)> {
    if el.kind != "Spinner" {
        return None;
    }
    let (first, field) = el.name.split_once(' ').unwrap_or((&el.name, ""));
    let part = match first.to_lowercase().as_str() {
        "day" => Part::Day,
        "month" => Part::Month,
        "year" => Part::Year,
        _ => return None,
    };
    Some((part, field))
}

/// Year, month and day of "2027-05-07", "7 May 2027", "May 7, 2027" or "7/5/2027".
/// `month_first` settles the last one when it could be read both ways.
pub fn read(text: &str, month_first: bool) -> Option<(u32, u32, u32)> {
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let [a, b, c] = words.as_slice() else { return None };
    let month = |w: &str| {
        let w = w.to_lowercase();
        let known = w.len() >= 3 && w.chars().all(|c| c.is_ascii_lowercase());
        MONTHS.iter().position(|m| known && w.starts_with(m)).map(|i| i as u32 + 1)
    };
    let num = |w: &str| w.trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse::<u32>().ok();
    let (y, m, d) = if let Some(m) = month(a) {
        (num(c)?, m, num(b)?)
    } else if let Some(m) = month(b) {
        if a.len() == 4 { (num(a)?, m, num(c)?) } else { (num(c)?, m, num(a)?) }
    } else if a.len() == 4 {
        (num(a)?, num(b)?, num(c)?)
    } else {
        let (a, b) = (num(a)?, num(b)?);
        let (m, d) = if a > 12 || (b <= 12 && !month_first) { (b, a) } else { (a, b) };
        (num(c)?, m, d)
    };
    ((1000..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)).then_some((y, m, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_dates_the_way_people_write_them() {
        let day = Some((2027, 5, 7));
        for t in ["2027-05-07", "7 May 2027", "May 7, 2027", "7th May 2027", "2027 May 7", "07-May-2027"] {
            assert_eq!(read(t, true), day, "{t}");
            assert_eq!(read(t, false), day, "{t}");
        }
        assert_eq!(read("05/07/2027", true), day);
        assert_eq!(read("07/05/2027", false), day);
        assert_eq!(read("25/12/2027", true), Some((2027, 12, 25)));
        assert_eq!(read("12/25/2027", false), Some((2027, 12, 25)));
        for t in ["5", "2027", "tomorrow", "Maya 7 2027 x", "7 13 27", "2027-13-01", "see you soon", "555-0169"] {
            assert_eq!(read(t, true), None, "{t}");
        }
    }

    #[test]
    fn knows_the_boxes_of_a_date_field() {
        let el = |kind: &str, name: &str| El { kind: kind.into(), name: name.into(), ..Default::default() };
        assert_eq!(part(&el("Spinner", "Month Earliest start date")), Some((Part::Month, "Earliest start date")));
        assert_eq!(part(&el("Spinner", "Volume")), None);
        assert_eq!(part(&el("Edit", "Day one")), None);
    }
}
