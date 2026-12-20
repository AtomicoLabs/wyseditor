use unicode_segmentation::UnicodeSegmentation;

pub fn grapheme_count(text: &str) -> usize {
    text.graphemes(true).count()
}

pub fn split_graphemes(text: &str) -> Vec<&str> {
    text.graphemes(true).collect()
}

pub fn grapheme_slice(text: &str, start: usize, end: usize) -> String {
    text.graphemes(true)
        .skip(start)
        .take(end.saturating_sub(start))
        .collect()
}

pub fn grapheme_prefix(text: &str, offset: usize) -> String {
    text.graphemes(true).take(offset).collect()
}

pub fn grapheme_suffix(text: &str, offset: usize) -> String {
    text.graphemes(true).skip(offset).collect()
}
