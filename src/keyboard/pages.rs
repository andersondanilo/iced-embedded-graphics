//! The key pages of the keyboard: letters, symbols and accented letters.

/// A page of keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    /// QWERTY letters.
    #[default]
    Letters,
    /// Digits and punctuation.
    Symbols,
    /// Accented letters (Portuguese, Spanish, French...).
    Accents,
}

/// The state of the shift key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shift {
    /// Lower case.
    #[default]
    Off,
    /// Upper case for the next character only.
    Once,
    /// Upper case until shift is tapped again.
    Locked,
}

impl Shift {
    /// The state after tapping shift: off → once → locked → off.
    pub(crate) fn next(self) -> Self {
        match self {
            Shift::Off => Shift::Once,
            Shift::Once => Shift::Locked,
            Shift::Locked => Shift::Off,
        }
    }

    /// Whether characters are upper case.
    pub(crate) fn is_active(self) -> bool {
        self != Shift::Off
    }
}

/// What a key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// Types a character (upper case when shifted).
    Char(char),
    /// Types a space.
    Space,
    /// Deletes the character before the cursor.
    Backspace,
    /// Submits the input.
    Enter,
    /// Unfocuses the input (an `Escape` key press).
    Hide,
    /// Cycles the shift state.
    Shift,
    /// Switches to another page.
    Page(Page),
}

/// A key: its action and its width, in units (a letter is 2 units).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Key {
    pub action: Action,
    pub weight: u16,
}

const fn c(c: char) -> Key {
    Key {
        action: Action::Char(c),
        weight: 2,
    }
}

const fn k(action: Action, weight: u16) -> Key {
    Key { action, weight }
}

const SHIFT: Key = k(Action::Shift, 3);
const BACKSPACE: Key = k(Action::Backspace, 3);
const SPACE: Key = k(Action::Space, 6);
const ENTER: Key = k(Action::Enter, 3);
const HIDE: Key = k(Action::Hide, 3);
const LETTERS: Key = k(Action::Page(Page::Letters), 3);
const SYMBOLS: Key = k(Action::Page(Page::Symbols), 3);
const ACCENTS: Key = k(Action::Page(Page::Accents), 3);

const LETTER_ROWS: &[&[Key]] = &[
    &[
        c('q'),
        c('w'),
        c('e'),
        c('r'),
        c('t'),
        c('y'),
        c('u'),
        c('i'),
        c('o'),
        c('p'),
    ],
    &[
        c('a'),
        c('s'),
        c('d'),
        c('f'),
        c('g'),
        c('h'),
        c('j'),
        c('k'),
        c('l'),
    ],
    &[
        SHIFT,
        c('z'),
        c('x'),
        c('c'),
        c('v'),
        c('b'),
        c('n'),
        c('m'),
        BACKSPACE,
    ],
    &[SYMBOLS, ACCENTS, SPACE, ENTER, HIDE],
];

const SYMBOL_ROWS: &[&[Key]] = &[
    &[
        c('1'),
        c('2'),
        c('3'),
        c('4'),
        c('5'),
        c('6'),
        c('7'),
        c('8'),
        c('9'),
        c('0'),
    ],
    &[
        c('@'),
        c('#'),
        c('$'),
        c('%'),
        c('&'),
        c('*'),
        c('-'),
        c('+'),
        c('('),
        c(')'),
    ],
    &[
        c('!'),
        c('?'),
        c(','),
        c('.'),
        c(':'),
        c(';'),
        c('\''),
        c('"'),
        c('/'),
        k(Action::Backspace, 2),
    ],
    &[LETTERS, ACCENTS, SPACE, ENTER, HIDE],
];

const ACCENT_ROWS: &[&[Key]] = &[
    &[
        c('á'),
        c('à'),
        c('â'),
        c('ã'),
        c('ä'),
        c('é'),
        c('è'),
        c('ê'),
        c('ë'),
        c('í'),
    ],
    &[
        c('ì'),
        c('î'),
        c('ï'),
        c('ó'),
        c('ò'),
        c('ô'),
        c('õ'),
        c('ö'),
        c('ú'),
    ],
    &[
        SHIFT,
        c('ù'),
        c('û'),
        c('ü'),
        c('ç'),
        c('ñ'),
        c('¿'),
        c('¡'),
        BACKSPACE,
    ],
    &[LETTERS, SYMBOLS, SPACE, ENTER, HIDE],
];

impl Page {
    /// The rows of keys of the page, top to bottom.
    pub(crate) fn rows(self) -> &'static [&'static [Key]] {
        match self {
            Page::Letters => LETTER_ROWS,
            Page::Symbols => SYMBOL_ROWS,
            Page::Accents => ACCENT_ROWS,
        }
    }
}

/// The number of rows of every page.
pub(crate) const ROWS: usize = 4;

/// The character typed by a character key, upper case when shifted.
///
/// Characters whose upper case is not a single character (e.g. `ß`) are
/// typed unchanged.
pub(crate) fn shifted(c: char, shift: Shift) -> char {
    if !shift.is_active() {
        return c;
    }

    let mut upper = c.to_uppercase();

    match (upper.next(), upper.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_has_four_rows() {
        for page in [Page::Letters, Page::Symbols, Page::Accents] {
            assert_eq!(page.rows().len(), ROWS, "{page:?}");
        }
    }

    #[test]
    fn shift_cycles() {
        assert_eq!(Shift::Off.next(), Shift::Once);
        assert_eq!(Shift::Once.next(), Shift::Locked);
        assert_eq!(Shift::Locked.next(), Shift::Off);
    }

    #[test]
    fn shift_uppercases_accents() {
        assert_eq!(shifted('ã', Shift::Once), 'Ã');
        assert_eq!(shifted('ç', Shift::Locked), 'Ç');
        assert_eq!(shifted('ç', Shift::Off), 'ç');
        assert_eq!(shifted('¿', Shift::Once), '¿');
    }

    #[test]
    fn accents_are_latin_1() {
        // The bundled fonts cover Latin-1 (tools/fontgen).
        for row in Page::Accents.rows() {
            for key in *row {
                if let Action::Char(c) = key.action {
                    assert!(c as u32 <= 0xFF, "{c}");
                    assert!(shifted(c, Shift::Once) as u32 <= 0xFF, "{c}");
                }
            }
        }
    }
}
