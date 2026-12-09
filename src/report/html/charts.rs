//! Inline SVG/CSS charts. Series colours come from evenly spread hues
//! (golden angle), so neighbouring slices/bars stay distinguishable in
//! both themes; labels always carry the value too (never colour-only).

use crate::format::html_escape as esc;
use std::collections::HashMap;

pub fn series_hues(names: &[String]) -> HashMap<String, u16> {
    let base = names
        .first()
        .map(|n| crate::languages::hue_for(n) as f64)
        .unwrap_or(210.0);
    names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let hue = (base + i as f64 * 137.508) % 360.0;
            (n.clone(), hue as u16)
        })
        .collect()
}

pub fn hsl(hue: u16) -> String {
    format!("hsl({hue} 65% 52%)")
}

/// Donut chart of (label, value, hue); values need not sum to a constant.
pub fn donut(parts: &[(String, u64, u16)], center_top: &str, center_bottom: &str) -> String {
    let total: u64 = parts.iter().map(|(_, v, _)| *v).sum();
    if total == 0 {
        return String::from("<p class=\"dws-muted\">No data.</p>");
    }
    let r = 70.0f64;
    let c = 2.0 * std::f64::consts::PI * r;
    let mut s = String::from(
        "<svg viewBox=\"0 0 180 180\" width=\"180\" height=\"180\" role=\"img\" aria-label=\"Share chart\">",
    );
    s.push_str("<g transform=\"rotate(-90 90 90)\">");
    let mut acc = 0.0f64;
    for (label, value, hue) in parts {
        let frac = *value as f64 / total as f64;
        let len = frac * c;
        s.push_str(&format!(
            "<circle cx=\"90\" cy=\"90\" r=\"{r}\" fill=\"none\" stroke=\"{}\" stroke-width=\"26\" stroke-dasharray=\"{len:.1} {:.1}\" stroke-dashoffset=\"{:.1}\"><title>{}: {}</title></circle>",
            hsl(*hue),
            c - len,
            -acc,
            esc(label),
            value
        ));
        acc += len;
    }
    s.push_str("</g>");
    s.push_str(&format!(
        "<text x=\"90\" y=\"88\" text-anchor=\"middle\" font-size=\"20\" font-weight=\"600\" fill=\"var(--dws-text)\">{}</text>",
        esc(center_top)
    ));
    s.push_str(&format!(
        "<text x=\"90\" y=\"106\" text-anchor=\"middle\" font-size=\"11\" fill=\"var(--dws-text-muted)\">{}</text>",
        esc(center_bottom)
    ));
    s.push_str("</svg>");
    s
}

pub fn legend(parts: &[(String, String, u16)]) -> String {
    let mut s = String::from("<div class=\"legend\">");
    for (label, value, hue) in parts {
        s.push_str(&format!(
            "<div class=\"row\"><span class=\"dot\" style=\"background:{}\"></span><span>{}</span><span class=\"v\">{}</span></div>",
            hsl(*hue),
            esc(label),
            esc(value)
        ));
    }
    s.push_str("</div>");
    s
}

pub fn bar_row(label: &str, value_text: &str, frac_of_max: f64, hue: u16) -> String {
    let w = (frac_of_max * 100.0).clamp(0.0, 100.0);
    format!(
        "<div class=\"bar-row\"><span class=\"lbl\" title=\"{}\">{}</span><div class=\"bar\"><i style=\"width:{w:.1}%;background:{}\"></i></div><span class=\"val\">{}</span></div>",
        esc(label),
        esc(label),
        hsl(hue),
        esc(value_text)
    )
}
