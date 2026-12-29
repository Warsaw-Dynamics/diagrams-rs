//! Splits what stands between `[[` and `]]`.
//! Follows PlantUML MIT klimt.creole.command.CommandCreoleUrl. Copyright 2009-2024 Arnaud Roques.

/// The parts of `address{tooltip} label`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Hyperlink {
    pub address: String,
    pub tooltip: Option<String>,
    pub label: String,
}

pub(super) fn split_link(text: &str) -> Hyperlink {
    let text = text.trim();
    let (before, tooltip, after) = match (text.find('{'), text.rfind('}')) {
        (Some(open), Some(close)) if open < close => (
            &text[..open],
            Some(text[open + 1..close].to_owned()),
            &text[close + 1..],
        ),
        _ => (text, None, ""),
    };
    let (address, label) = match before
        .strip_prefix('"')
        .and_then(|rest| rest.split_once('"'))
    {
        Some((address, label)) => (address.trim(), label),
        None => before
            .split_once(char::is_whitespace)
            .unwrap_or((before, "")),
    };
    let label = format!("{}{after}", label.trim_start());
    let label = match label.trim() {
        "" if address.is_empty() => tooltip.as_deref().unwrap_or(""),
        "" => address,
        label => label,
    };
    Hyperlink {
        address: address.to_owned(),
        label: label.to_owned(),
        tooltip,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_split_the_address_the_tooltip_and_the_label() {
        // given
        let text = "http://x.y{tip} here";
        // when
        let link = split_link(text);
        // then
        assert_eq!(link.address, "http://x.y");
        assert_eq!(link.tooltip.as_deref(), Some("tip"));
        assert_eq!(link.label, "here");
    }
}
